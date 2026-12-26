//! Integration tests for `bdnd` middleware, retry policies, rate limiter, clock,
//! session persistence, auth bootstrap, pagination, mkdir_all, and async task polling.

use async_trait::async_trait;
use bdnd::{
    Bdnd, ExponentialBackoff, FileOpOptions, FixedClock, HeaderInterceptor, JsonFileSessionStore,
    ListOptions, PollOptions, QueryParamInterceptor, Result, SessionStore, StoredProfile,
    TokenBucket, Transport, TransportResponse,
};
use bdnd_core::crypto::{DevUid, PcGuid};
use bdnd_core::types::{RemotePath, VipType};
use bdnd_core::{ClientConfig, NetdiskCookies, SessionState, WireRequest};
use bytes::Bytes;
use http::HeaderMap;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

type MockHandler =
    Box<dyn Fn(&WireRequest, usize) -> Result<TransportResponse> + Send + Sync + 'static>;

struct MockTransport {
    requests: Mutex<Vec<WireRequest>>,
    handler: MockHandler,
    calls: AtomicUsize,
}

impl MockTransport {
    fn new(
        handler: impl Fn(&WireRequest, usize) -> Result<TransportResponse> + Send + Sync + 'static,
    ) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            handler: Box::new(handler),
            calls: AtomicUsize::new(0),
        }
    }

    async fn recorded(&self) -> Vec<WireRequest> {
        self.requests.lock().await.clone()
    }
}

#[async_trait]
impl Transport for MockTransport {
    async fn send(&self, req: WireRequest) -> Result<TransportResponse> {
        let idx = self.calls.fetch_add(1, Ordering::SeqCst);
        self.requests.lock().await.push(req.clone());
        (self.handler)(&req, idx)
    }

    async fn get_range(
        &self,
        _url: &str,
        _user_agent: &str,
        _start: u64,
        _end: u64,
        _extra_headers: &[(String, String)],
    ) -> Result<TransportResponse> {
        panic!("unexpected get_range call")
    }
}

fn json_resp(status: u16, value: serde_json::Value) -> TransportResponse {
    TransportResponse {
        status,
        headers: HeaderMap::new(),
        body: Bytes::from(serde_json::to_vec(&value).unwrap()),
    }
}

fn test_devuid() -> DevUid {
    DevUid::generate(
        "A1B2C3D4E5F6478990123456789ABCDE",
        &PcGuid {
            cpu: "0".into(),
            disk: "0".into(),
            mac: "001122334455".into(),
            vol: "1A2B3C4D".into(),
        },
    )
    .unwrap()
}

fn test_session() -> SessionState {
    SessionState::personal(
        NetdiskCookies {
            bduss: "TEST_BDUSS".into(),
            stoken: "TEST_STOKEN".into(),
        },
        1_234_567_890,
        "TEST_BDSTOKEN",
        "TEST_SIGN_KEY",
        VipType::Svip,
        5,
    )
}

#[tokio::test]
async fn test_interceptors_fixed_clock_and_retry_on_429_and_errno_31034() {
    let transport = Arc::new(MockTransport::new(|_req, idx| match idx {
        0 => Ok(json_resp(429, json!({"error": "slow down"}))),
        1 => Ok(json_resp(
            200,
            json!({"errno": 31034, "errmsg": "rate limited"}),
        )),
        _ => Ok(json_resp(
            200,
            json!({"errno": 0, "total": 1000, "used": 250, "free": 750, "expire": false}),
        )),
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .clock(FixedClock(1_700_000_000))
        .transport_arc(transport.clone())
        .interceptor(HeaderInterceptor::new("X-Custom", "hello"))
        .interceptor(QueryParamInterceptor::new("trace", "abc"))
        .retry_policy(
            ExponentialBackoff::new(4)
                .base_delay(Duration::from_millis(1))
                .jitter(false),
        )
        .build()
        .unwrap();

    let quota = client.fs().quota().await.unwrap();
    assert_eq!(quota.total, 1000);
    assert_eq!(quota.used, 250);

    let reqs = transport.recorded().await;
    assert_eq!(reqs.len(), 3);
    for r in &reqs {
        assert!(r.url.contains("time=1700000000"));
        assert!(r.url.contains("trace=abc"));
        assert!(
            r.headers
                .iter()
                .any(|(k, v)| k == "X-Custom" && v == "hello")
        );
    }
}

#[tokio::test]
async fn test_token_bucket_rate_limiter_paces_calls() {
    let bucket = TokenBucket::requests_per_sec(20.0); // burst 1.0, 50ms per token
    let start = Instant::now();
    use bdnd::RateLimiter;
    bucket.acquire(1).await;
    bucket.acquire(1).await;
    assert!(start.elapsed() >= Duration::from_millis(40));
}

#[tokio::test]
async fn test_session_store_json_roundtrip() {
    let dir = std::env::temp_dir().join(format!("bdnd-store-test-{}", std::process::id()));
    let path = dir.join("session.json");
    let store = JsonFileSessionStore::new(&path);

    let profile = StoredProfile {
        client_config: ClientConfig::windows_default(test_devuid()),
        session: Some(test_session()),
        dss: None,
    };
    store.save(&profile).await.unwrap();
    let loaded = store.load().await.unwrap().expect("stored profile");
    assert_eq!(loaded.session, profile.session);

    store.clear().await.unwrap();
    assert!(store.load().await.unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_login_with_cookies_full_bootstrap_and_rc4() {
    // Encrypt "my_real_sign_key" with RC4(key=str(uk_to_uid(uk))) matching bdnd-core::crypto::decrypt_sign_key.
    fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
        let mut s: Vec<u8> = (0..=255).collect();
        let mut j = 0usize;
        for i in 0..256 {
            j = (j + s[i] as usize + key[i % key.len()] as usize) & 0xff;
            s.swap(i, j);
        }
        let mut i = 0usize;
        j = 0;
        data.iter()
            .map(|&b| {
                i = (i + 1) & 0xff;
                j = (j + s[i] as usize) & 0xff;
                s.swap(i, j);
                b ^ s[(s[i] as usize + s[j] as usize) & 0xff]
            })
            .collect()
    }
    use base64::Engine;
    let uk = 1_234_567_890u64;
    let uid = bdnd_core::crypto::uk_to_uid(uk);
    assert_ne!(uk, uid);
    let encrypted_uinfo = base64::engine::general_purpose::STANDARD
        .encode(rc4(uid.to_string().as_bytes(), b"my_real_sign_key"));

    let transport = Arc::new(MockTransport::new(move |req, _| {
        if req.url.contains("/api/account/uinfo") {
            Ok(json_resp(200, json!({"errno": 0, "uk": uk})))
        } else if req.url.contains("/api/loginStatus") {
            assert!(req.url.contains("clienttype=8"), "url={}", req.url);
            assert!(req.url.contains("channel="), "url={}", req.url);
            assert!(req.url.contains("version="), "url={}", req.url);
            assert!(req.url.contains("devuid="), "url={}", req.url);
            assert!(req.url.contains("logid="), "url={}", req.url);
            Ok(json_resp(
                200,
                json!({"errno": 0, "login_info": {"uk": uk, "username": "alice", "bdstoken": "BDS123"}}),
            ))
        } else if req.url.contains("/api/report/user") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "uinfo": encrypted_uinfo}),
            ))
        } else if req.url.contains("/rest/2.0/membership/user") {
            Ok(json_resp(
                200,
                json!({
                    "error_code": 0,
                    "currenttime": 1000,
                    "product_infos": [{"product_name": "svip2_nd", "status": 0, "end_time": 2000}],
                    "level_info": {"current_level": 7}
                }),
            ))
        } else {
            panic!("unexpected URL: {}", req.url)
        }
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .transport_arc(transport)
        .build()
        .unwrap();

    let sess = client
        .auth()
        .login_with_cookies("BDUSS_VAL", "STOKEN_VAL")
        .await
        .unwrap();
    assert_eq!(sess.uk, uk);
    assert_eq!(sess.uid, uid);
    assert_eq!(sess.bdstoken, "BDS123");
    assert_eq!(sess.sign_key, "my_real_sign_key");
    assert_eq!(sess.vip, VipType::Svip);
    assert_eq!(sess.vip_level, 7);
}

#[tokio::test]
async fn test_list_all_mkdir_all_and_async_delete_polling() {
    let poll_states = Arc::new(std::sync::Mutex::new(VecDeque::from([
        "running", "success",
    ])));
    let created = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let poll_clone = Arc::clone(&poll_states);
    let created_clone = Arc::clone(&created);

    let transport = Arc::new(MockTransport::new(move |req, _| {
        if req.url.contains("/api/list") {
            if req.url.contains("start=0") {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "list": [
                            {"fs_id": 1, "path": "/a"},
                            {"fs_id": 2, "path": "/b"}
                        ]
                    }),
                ))
            } else {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "list": [{"fs_id": 3, "path": "/c"}]
                    }),
                ))
            }
        } else if req.url.contains("/api/create") {
            let body = req
                .body_bytes()
                .map(|(_, b)| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            if body.contains("path=%2Fparent") && !body.contains("child") {
                created_clone.lock().unwrap().push("/parent".into());
                Ok(json_resp(200, json!({"errno": -8}))) // already exists
            } else {
                created_clone.lock().unwrap().push("/parent/child".into());
                Ok(json_resp(200, json!({"errno": 0, "fs_id": 99})))
            }
        } else if req.url.contains("/api/filemanager") {
            assert!(
                !req.url.contains("onnest="),
                "delete must omit onnest: {}",
                req.url
            );
            Ok(json_resp(200, json!({"errno": 0, "taskid": 777})))
        } else if req.url.contains("/api/taskquery") {
            let next = poll_clone.lock().unwrap().pop_front().unwrap_or("success");
            Ok(json_resp(
                200,
                json!({"errno": 0, "status": next, "task_errno": 0}),
            ))
        } else {
            panic!("unexpected URL: {}", req.url)
        }
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport_arc(transport)
        .build()
        .unwrap();

    let all = client
        .fs()
        .list_all(
            &RemotePath::root(),
            &ListOptions {
                limit: 2,
                ..ListOptions::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(all.len(), 3);

    client
        .fs()
        .mkdir_all(&RemotePath::new("/parent/child").unwrap())
        .await
        .unwrap();
    assert_eq!(*created.lock().unwrap(), vec!["/parent", "/parent/child"]);

    let del_opts = FileOpOptions {
        wait: true,
        poll: PollOptions {
            interval: Duration::from_millis(1),
            timeout: Some(Duration::from_secs(5)),
            cancel: None,
        },
        ..FileOpOptions::default()
    };
    let resp = client
        .fs()
        .delete(&[RemotePath::new("/parent/child").unwrap()], &del_opts)
        .await
        .unwrap();
    assert_eq!(resp.taskid, Some(777));
    assert!(poll_states.lock().unwrap().is_empty());
}

#[tokio::test]
async fn test_share_short_url_info_and_link_parser() {
    let parsed = bdnd::parse_share_link("https://pan.baidu.com/s/1AbCdEfG?pwd=wxyz");
    assert_eq!(parsed.shorturl, "1AbCdEfG");
    assert_eq!(parsed.surl, "AbCdEfG");
    assert_eq!(parsed.pwd.as_deref(), Some("wxyz"));

    let transport = Arc::new(MockTransport::new(|req: &WireRequest, _| {
        assert!(req.url.contains("/api/shorturlinfo"));
        assert!(req.url.contains("shorturl=1AbCdEfG"));
        Ok(json_resp(
            200,
            json!({
                "errno": 0,
                "shareid": 999111,
                "uk": 222333,
                "list": [{"fs_id": 42, "path": "/shared.bin", "size": 128}]
            }),
        ))
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport_arc(transport)
        .build()
        .unwrap();

    let info = client
        .share()
        .short_url_info(&parsed.shorturl)
        .await
        .unwrap();
    assert_eq!(info.shareid, Some(999111));
    assert_eq!(info.uk, Some(222333));
    assert_eq!(info.list.len(), 1);
}

#[tokio::test]
async fn test_qr_wait_for_login_cancels_immediately_during_long_poll() {
    struct HangingPollTransport;

    #[async_trait]
    impl Transport for HangingPollTransport {
        async fn send(&self, req: WireRequest) -> Result<TransportResponse> {
            if req.url.contains("/v2/api/getqrcode") {
                Ok(json_resp(
                    200,
                    json!({"errno": 0, "imgurl": "//example.com/qr.png", "sign": "CHAN_1"}),
                ))
            } else if req.url.contains("/channel/unicast") {
                tokio::time::sleep(Duration::from_secs(30)).await;
                Ok(json_resp(200, json!({"errno": 1})))
            } else {
                panic!("unexpected URL: {}", req.url)
            }
        }

        async fn get_range(
            &self,
            _: &str,
            _: &str,
            _: u64,
            _: u64,
            _: &[(String, String)],
        ) -> Result<TransportResponse> {
            panic!("unexpected get_range")
        }
    }

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .transport(HangingPollTransport)
        .build()
        .unwrap();

    let qr = client.auth().start_qr_login().await.unwrap();
    let cancel = bdnd::CancelToken::new();
    let cancel_bg = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(30)).await;
        cancel_bg.cancel();
    });

    let start = Instant::now();
    let err = qr
        .wait_for_login(Duration::from_secs(30), Some(&cancel), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, bdnd::Error::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[tokio::test]
async fn test_builder_device_overrides_survive_build_and_load() {
    let store = Arc::new(bdnd::MemorySessionStore::new());
    let stored = StoredProfile {
        client_config: ClientConfig::windows_default(test_devuid()),
        session: Some(test_session()),
        dss: None,
    };
    store.save(&stored).await.unwrap();

    let client = Bdnd::builder()
        .session_store_arc(store)
        .transport(MockTransport::new(|_, _| panic!("unused")))
        .platform(bdnd_core::types::Platform::Mac)
        .os_ver("14.6.1")
        .channel_id("1099a")
        .sdk_ver("1.9.9.9")
        .build_and_load()
        .await
        .unwrap();

    let sess = client.session().await.expect("session preserved");
    assert_eq!(sess.uk, test_session().uk);

    let cfg = client.config().await;
    assert_eq!(cfg.platform, bdnd_core::types::Platform::Mac);
    assert_eq!(cfg.os_ver, "14.6.1");
    assert_eq!(cfg.channel_id, "1099a");
    assert_eq!(cfg.sdk_ver, "1.9.9.9");
    assert_eq!(cfg.devuid, test_devuid());
}

fn test_encrypted_uinfo(uk: &str, sign_key: &str) -> String {
    let mut s: Vec<u8> = (0..=255).collect();
    let key = uk.as_bytes();
    let mut j = 0usize;
    for i in 0..256 {
        j = (j + s[i] as usize + key[i % key.len()] as usize) & 0xff;
        s.swap(i, j);
    }
    let mut i = 0usize;
    j = 0;
    let enc: Vec<u8> = sign_key
        .as_bytes()
        .iter()
        .map(|&b| {
            i = (i + 1) & 0xff;
            j = (j + s[i] as usize) & 0xff;
            s.swap(i, j);
            b ^ s[(s[i] as usize + s[j] as usize) & 0xff]
        })
        .collect();
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(enc)
}

#[tokio::test]
async fn test_qr_url_normalization() {
    for (raw, expected) in [
        (
            "passport.baidu.com/v2/api/qrcode?sign=abc",
            "https://passport.baidu.com/v2/api/qrcode?sign=abc",
        ),
        (
            "//passport.baidu.com/v2/api/qrcode?sign=abc",
            "https://passport.baidu.com/v2/api/qrcode?sign=abc",
        ),
        (
            "https://passport.baidu.com/v2/api/qrcode?sign=abc",
            "https://passport.baidu.com/v2/api/qrcode?sign=abc",
        ),
    ] {
        let raw_owned = raw.to_owned();
        let client = Bdnd::builder()
            .devuid(test_devuid())
            .transport(MockTransport::new(move |req, _| {
                assert!(req.url.contains("/v2/api/getqrcode"));
                Ok(json_resp(
                    200,
                    json!({"errno": 0, "imgurl": raw_owned, "sign": "SIGN1"}),
                ))
            }))
            .build()
            .unwrap();
        let qr = client.auth().start_qr_login().await.unwrap();
        assert_eq!(qr.qr_url(), expected);
    }
}

#[tokio::test]
async fn test_qr_wait_for_login_uses_nested_stoken_list_without_passport_auth() {
    let uk = 1_234_567_890u64;
    let uid = bdnd_core::crypto::uk_to_uid(uk);
    let encrypted_uinfo = test_encrypted_uinfo(&uid.to_string(), "qr_sign_key_1");
    let saw_passport_auth = Arc::new(AtomicUsize::new(0));
    let saw_flag = Arc::clone(&saw_passport_auth);

    let transport = Arc::new(MockTransport::new(move |req, _| {
        if req.url.contains("/v2/api/getqrcode") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "imgurl": "passport.baidu.com/v2/api/qrcode?sign=S1", "sign": "S1"}),
            ))
        } else if req.url.contains("/channel/unicast") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "channel_id": "S1", "channel_v": r#"{"status":0,"v":"TICKET_1"}"#}),
            ))
        } else if req.url.contains("/v2/api/bdusslogin") {
            Ok(json_resp(
                200,
                json!({
                    "errno": 110000,
                    "errmsg": "",
                    "res": {
                        "bduss": "NESTED_BDUSS",
                        "ptoken": "NESTED_PTOKEN",
                        "stoken_list": { "netdisk": "DIRECT_NETDISK_STOKEN" },
                        "uid": uid,
                        "uname": "alice"
                    }
                }),
            ))
        } else if req.url.contains("/v3/login/api/auth") {
            saw_flag.fetch_add(1, Ordering::SeqCst);
            panic!("should not call /v3/login/api/auth when stoken_list.netdisk is present");
        } else if req.url.contains("/api/account/uinfo") {
            let cookie = req
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("cookie"))
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            assert!(cookie.contains("BDUSS=NESTED_BDUSS"));
            assert!(cookie.contains("STOKEN=DIRECT_NETDISK_STOKEN"));
            Ok(json_resp(200, json!({"errno": 0, "uk": uk})))
        } else if req.url.contains("/api/loginStatus") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "login_info": {"uk": uk, "username": "alice", "bdstoken": "BDS_QR1"}}),
            ))
        } else if req.url.contains("/api/report/user") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "uinfo": encrypted_uinfo}),
            ))
        } else if req.url.contains("/rest/2.0/membership/user") {
            Ok(json_resp(
                200,
                json!({
                    "error_code": 0,
                    "currenttime": 1000,
                    "product_infos": [],
                    "level_info": {"current_level": 2}
                }),
            ))
        } else {
            panic!("unexpected URL: {}", req.url)
        }
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .transport_arc(transport)
        .build()
        .unwrap();

    let qr = client.auth().start_qr_login().await.unwrap();
    let sess = qr
        .wait_for_login(Duration::from_secs(5), None, |_| {})
        .await
        .unwrap();
    assert_eq!(saw_passport_auth.load(Ordering::SeqCst), 0);
    assert_eq!(sess.cookies.bduss, "NESTED_BDUSS");
    assert_eq!(sess.cookies.stoken, "DIRECT_NETDISK_STOKEN");
    assert_eq!(sess.uk, uk);
    assert_eq!(sess.uid, uid);
    assert_eq!(sess.sign_key, "qr_sign_key_1");
}

#[tokio::test]
async fn test_qr_wait_for_login_falls_back_to_passport_auth_with_nested_creds() {
    let uk = 1_234_567_890u64;
    let uid = bdnd_core::crypto::uk_to_uid(uk);
    let encrypted_uinfo = test_encrypted_uinfo(&uid.to_string(), "qr_sign_key_2");
    let auth_body_captured = Arc::new(std::sync::Mutex::new(String::new()));
    let auth_body_clone = Arc::clone(&auth_body_captured);

    let transport = Arc::new(MockTransport::new(move |req, _| {
        if req.url.contains("/v2/api/getqrcode") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "imgurl": "//passport.baidu.com/v2/api/qrcode?sign=S2", "sign": "S2"}),
            ))
        } else if req.url.contains("/channel/unicast") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "channel_id": "S2", "channel_v": r#"{"status":0,"v":"TICKET_2"}"#}),
            ))
        } else if req.url.contains("/v2/api/bdusslogin") {
            Ok(json_resp(
                200,
                json!({
                    "errno": 0,
                    "res": {
                        "bduss": "FALLBACK_BDUSS",
                        "ptoken": "FALLBACK_PTOKEN"
                    }
                }),
            ))
        } else if req.url.contains("/v3/login/api/auth") {
            let body = req
                .body_bytes()
                .map(|(_, b)| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            *auth_body_clone.lock().unwrap() = body;
            Ok(json_resp(
                200,
                json!({"errno": 0, "stoken_list": {"netdisk": "EXCHANGED_STOKEN"}}),
            ))
        } else if req.url.contains("/api/account/uinfo") {
            Ok(json_resp(200, json!({"errno": 0, "uk": uk})))
        } else if req.url.contains("/api/loginStatus") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "login_info": {"uk": uk, "username": "bob", "bdstoken": "BDS_QR2"}}),
            ))
        } else if req.url.contains("/api/report/user") {
            Ok(json_resp(
                200,
                json!({"errno": 0, "uinfo": encrypted_uinfo}),
            ))
        } else if req.url.contains("/rest/2.0/membership/user") {
            Ok(json_resp(
                200,
                json!({
                    "error_code": 0,
                    "currenttime": 1000,
                    "product_infos": [],
                    "level_info": {"current_level": 1}
                }),
            ))
        } else {
            panic!("unexpected URL: {}", req.url)
        }
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .transport_arc(transport)
        .build()
        .unwrap();

    let qr = client.auth().start_qr_login().await.unwrap();
    let sess = qr
        .wait_for_login(Duration::from_secs(5), None, |_| {})
        .await
        .unwrap();
    let body = auth_body_captured.lock().unwrap().clone();
    assert!(body.contains("bduss=FALLBACK_BDUSS"), "body={body}");
    assert!(body.contains("ptoken=FALLBACK_PTOKEN"), "body={body}");
    assert_eq!(sess.cookies.bduss, "FALLBACK_BDUSS");
    assert_eq!(sess.cookies.stoken, "EXCHANGED_STOKEN");
    assert_eq!(sess.uk, uk);
    assert_eq!(sess.uid, uid);
    assert_eq!(sess.sign_key, "qr_sign_key_2");
}

#[tokio::test]
async fn test_login_with_bduss_ptoken_validates_empty_and_surfaces_errmsg() {
    let client = Bdnd::builder()
        .devuid(test_devuid())
        .transport(MockTransport::new(|req, _| {
            assert!(req.url.contains("/v3/login/api/auth"));
            Ok(json_resp(
                200,
                json!({"errno": 2, "errmsg": "Auth Login Params Not Corret"}),
            ))
        }))
        .build()
        .unwrap();

    let err_empty_bduss = client
        .auth()
        .login_with_bduss_ptoken("", "SOME_PTOKEN")
        .await
        .unwrap_err();
    assert!(matches!(
        err_empty_bduss,
        bdnd::Error::Core(bdnd_core::Error::MissingSessionState(_))
    ));

    let err_empty_ptoken = client
        .auth()
        .login_with_bduss_ptoken("SOME_BDUSS", "")
        .await
        .unwrap_err();
    assert!(matches!(
        err_empty_ptoken,
        bdnd::Error::Core(bdnd_core::Error::MissingSessionState(_))
    ));

    let err_api = client
        .auth()
        .login_with_bduss_ptoken("SOME_BDUSS", "SOME_PTOKEN")
        .await
        .unwrap_err();
    assert!(matches!(
        err_api,
        bdnd::Error::Api {
            ref endpoint,
            code: 2,
            ref message,
        } if endpoint == "/v3/login/api/auth" && message == "Auth Login Params Not Corret"
    ));
}

#[tokio::test]
async fn test_login_status_surfaces_show_msg() {
    let client = Bdnd::builder()
        .devuid(test_devuid())
        .transport(MockTransport::new(|req, _| {
            if req.url.contains("/api/account/uinfo") {
                Ok(json_resp(200, json!({"errno": 0, "uk": 1234567890u64})))
            } else if req.url.contains("/api/loginStatus") {
                assert!(req.url.contains("clienttype=8"), "url={}", req.url);
                Ok(json_resp(200, json!({"errno": 2, "show_msg": "参数错误"})))
            } else {
                panic!("unexpected URL: {}", req.url)
            }
        }))
        .build()
        .unwrap();

    let err = client
        .auth()
        .login_with_cookies("BDUSS_VAL", "STOKEN_VAL")
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        bdnd::Error::Api {
            ref endpoint,
            code: 2,
            ref message,
        } if endpoint == "/api/loginStatus" && message == "参数错误"
    ));
}

#[tokio::test]
async fn test_bom_stripping_unicast_expired_and_schema_regressions() {
    use bdnd_core::api::cloud_dl::CloudDlQueryTaskResponse;
    use bdnd_core::api::share::ShareTransferResponse;
    use bdnd_core::api::tickets::QuerySpeedupTicketsResponse;

    // 1. UTF-8 BOM + UnicastPoll errno=2 -> Expired
    let client = Bdnd::builder()
        .devuid(test_devuid())
        .transport(MockTransport::new(|req, _| {
            if req.url.contains("/v2/api/getqrcode") {
                Ok(TransportResponse {
                    status: 200,
                    headers: HeaderMap::new(),
                    body: Bytes::from_static(
                        b"\xEF\xBB\xBF{\"errno\":\"0\",\"imgurl\":\"//example.com/q.png\",\"sign\":\"S9\"}",
                    ),
                })
            } else if req.url.contains("/channel/unicast") {
                Ok(json_resp(200, json!({"errno": "2"})))
            } else {
                panic!("unexpected URL: {}", req.url)
            }
        }))
        .build()
        .unwrap();
    let qr = client.auth().start_qr_login().await.unwrap();
    assert_eq!(qr.poll_once().await.unwrap(), bdnd::QrPollStatus::Expired);

    // 2. ShareTransferResponse accepts task_id alias as string
    let st: ShareTransferResponse =
        serde_json::from_str(r#"{"errno":"0","task_id":"987654"}"#).unwrap();
    assert_eq!(st.taskid, Some(987_654));

    // 3. CloudDlQueryTaskResponse accepts PHP empty array [] for task_info
    let cd: CloudDlQueryTaskResponse = serde_json::from_str(r#"{"task_info":[]}"#).unwrap();
    assert!(cd.task_info.is_empty());

    // 4. QuerySpeedupTicketsResponse accepts negative speed_percent
    let tq: QuerySpeedupTicketsResponse =
        serde_json::from_str(r#"{"errno":"0","speed_percent":"-10","priviledge_list":null}"#)
            .unwrap();
    assert_eq!(tq.speed_percent, Some(-10));
    assert!(tq.priviledge_list.is_empty());
}

#[tokio::test]
async fn test_fs_walk_is_dfs_preorder() {
    let transport = Arc::new(MockTransport::new(|req: &WireRequest, _| {
        assert!(req.url.contains("/api/list"));
        let parsed = url::Url::parse(&req.url).unwrap();
        let dir = parsed
            .query_pairs()
            .find(|(k, _)| k == "dir")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default();
        let list = match dir.as_str() {
            "/" => json!([
                {"fs_id": 1, "path": "/sub", "server_filename": "sub", "size": 0, "isdir": 1},
                {"fs_id": 2, "path": "/top.txt", "server_filename": "top.txt", "size": 5, "isdir": 0}
            ]),
            "/sub" => json!([
                {"fs_id": 3, "path": "/sub/nested.bin", "server_filename": "nested.bin", "size": 10, "isdir": 0}
            ]),
            other => panic!("unexpected dir: {other}"),
        };
        Ok(json_resp(200, json!({"errno": 0, "list": list})))
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport_arc(transport)
        .build()
        .unwrap();

    let entries = client
        .fs()
        .walk(
            &RemotePath::root(),
            &bdnd::WalkOptions {
                max_depth: Some(2),
                list: ListOptions::default(),
            },
        )
        .await
        .unwrap();
    let got: Vec<(usize, String)> = entries
        .into_iter()
        .map(|e| (e.depth, e.meta.path))
        .collect();
    assert_eq!(
        got,
        vec![
            (0, "/sub".to_owned()),
            (1, "/sub/nested.bin".to_owned()),
            (0, "/top.txt".to_owned()),
        ]
    );
}

#[tokio::test]
async fn test_http_400_json_error_surfaces_as_api_error() {
    use bdnd_core::api::fs::Quota;

    let transport = Arc::new(MockTransport::new(|_, _| {
        Ok(json_resp(
            400,
            json!({"errno": 31304, "error_code": 31304, "error_msg": "non-media file"}),
        ))
    }));

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .retry_policy(bdnd::NoRetry)
        .transport_arc(transport)
        .build()
        .unwrap();

    let err = client.execute(&Quota::default()).await.unwrap_err();
    match err {
        bdnd::Error::Api {
            endpoint,
            code,
            message,
        } => {
            assert_eq!(endpoint, "/api/quota");
            assert_eq!(code, 31304);
            assert_eq!(message, "non-media file");
        }
        other => panic!("expected Error::Api, got {other:?}"),
    }
}
