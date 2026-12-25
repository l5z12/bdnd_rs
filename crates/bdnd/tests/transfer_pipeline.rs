//! Integration tests for `bdnd` upload and download pipelines:
//! - rapid upload hit
//! - chunked upload + partcommit + create commit + checkpoint resume + observer + cancel token
//! - encrypted multi-range download with real AES-128-CTR transit decryption, mirror fallback,
//!   MD5 verification, and unaligned `download_range`.

use aes::cipher::{KeyIvInit, StreamCipher};
use async_trait::async_trait;
use bdnd::{
    Bdnd, CancelToken, DownloadOptions, Error, JsonFileCheckpointer, NoRetry, TransferCheckpointer,
    TransferEvent, Transport, TransportResponse, UploadCheckpoint, UploadOptions, observer_fn,
};
use bdnd_core::crypto::{DevUid, PcGuid, md5_hex_lower};
use bdnd_core::types::{RemotePath, VipType};
use bdnd_core::{NetdiskCookies, SessionState, WireRequest};
use bytes::Bytes;
use http::HeaderMap;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tokio::sync::Mutex;

type Aes128Ctr = ctr::Ctr128BE<aes::Aes128>;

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
            bduss: "BDUSS_TEST".into(),
            stoken: "STOKEN_TEST".into(),
        },
        1_234_567_890,
        "BDS_TEST",
        "SK_TEST",
        VipType::Normal,
        0,
    )
}

fn json_resp(status: u16, v: serde_json::Value) -> TransportResponse {
    TransportResponse {
        status,
        headers: HeaderMap::new(),
        body: Bytes::from(serde_json::to_vec(&v).unwrap()),
    }
}

fn encrypt_slices(key_seed: &str, iv_seed: &str, slice_size: usize, plain: &[u8]) -> Vec<u8> {
    let mut out = plain.to_vec();
    let mut off = 0usize;
    while off < out.len() {
        let idx = (off / slice_size) as u64;
        let end = (off + slice_size).min(out.len());
        let key_d = Sha256::digest(format!("{key_seed}{idx}").as_bytes());
        let iv_d = Sha256::digest(format!("{iv_seed}{idx}").as_bytes());
        let mut iv = [0u8; 16];
        iv.copy_from_slice(&iv_d[..16]);
        let mut cipher = Aes128Ctr::new_from_slices(&key_d[..16], &iv).unwrap();
        cipher.apply_keystream(&mut out[off..end]);
        off = end;
    }
    out
}

#[tokio::test]
async fn test_rapid_upload_hit() {
    struct RapidMock;
    #[async_trait]
    impl Transport for RapidMock {
        async fn send(&self, req: WireRequest) -> bdnd::Result<TransportResponse> {
            assert!(req.url.contains("/api/rapidupload"));
            Ok(json_resp(200, json!({"errno": 0, "info": {"fs_id": 4242}})))
        }
        async fn get_range(
            &self,
            _: &str,
            _: &str,
            _: u64,
            _: u64,
            _: &[(String, String)],
        ) -> bdnd::Result<TransportResponse> {
            panic!("unexpected get_range")
        }
    }

    let events = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let ev_clone = Arc::clone(&events);
    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport(RapidMock)
        .build()
        .unwrap();

    let report = client
        .transfer()
        .upload_bytes(
            b"instant dedup payload",
            &RemotePath::new("/rapid.txt").unwrap(),
            &UploadOptions {
                observer: Arc::new(observer_fn(move |ev| {
                    ev_clone.lock().unwrap().push(format!("{ev:?}"));
                })),
                ..UploadOptions::default()
            },
        )
        .await
        .unwrap();

    assert!(report.rapid);
    assert_eq!(report.fs_id, 4242);
    assert_eq!(report.parts_uploaded, 0);
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.contains("UploadRapidHit"))
    );
}

#[tokio::test]
async fn test_chunked_upload_with_part_commit_resume_and_cancel() {
    let dir = std::env::temp_dir().join(format!("bdnd-up-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let cp_dir = dir.join("checkpoints");
    let file_path = dir.join("big.bin");
    // 5 MiB -> 2 chunks (4 MiB + 1 MiB)
    let payload = vec![0x5Au8; 5 * 1024 * 1024];
    std::fs::write(&file_path, &payload).unwrap();

    let fail_part1_once = Arc::new(AtomicBool::new(true));
    let part_commits = Arc::new(AtomicUsize::new(0));
    let uploads_seen = Arc::new(Mutex::new(Vec::<String>::new()));

    struct UploadMock {
        fail_part1_once: Arc<AtomicBool>,
        part_commits: Arc<AtomicUsize>,
        uploads_seen: Arc<Mutex<Vec<String>>>,
        part0_md5: String,
        part1_md5: String,
    }
    #[async_trait]
    impl Transport for UploadMock {
        async fn send(&self, req: WireRequest) -> bdnd::Result<TransportResponse> {
            if req.url.contains("/api/rapidupload") {
                Ok(json_resp(200, json!({"errno": 404})))
            } else if req.url.contains("/api/precreate") {
                Ok(json_resp(
                    200,
                    json!({"errno": 0, "uploadid": "UP_999", "return_type": 1, "block_list": [0, 1]}),
                ))
            } else if req.url.contains("/api/batch/getpartlist") {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "part_list": [{
                            "part_id": 1,
                            "part_size": 512,
                            "part_md5": self.part1_md5,
                            "part_crc32": 999
                        }]
                    }),
                ))
            } else if req.url.contains("method=locateupload") {
                Ok(json_resp(
                    200,
                    json!({"host": "c3.pcs.baidu.com", "servers": [{"server": "https://c3.pcs.baidu.com"}]}),
                ))
            } else if req.url.contains("method=upload") {
                let (ct, body) = req.body_bytes().unwrap();
                assert!(ct.starts_with("multipart/form-data; boundary="), "ct={ct}");
                assert!(
                    String::from_utf8_lossy(&body).contains("name=\"filename\"; filename=\"name\"")
                );
                assert!(req.url.contains("&rand=") && req.url.contains("&rand2="));
                let seq = if req.url.contains("partseq=0") {
                    "0"
                } else {
                    "1"
                };
                self.uploads_seen.lock().await.push(seq.to_owned());
                if seq == "1" && self.fail_part1_once.swap(false, Ordering::SeqCst) {
                    return Err(Error::Transport("simulated drop".into()));
                }
                let md5 = if seq == "0" {
                    &self.part0_md5
                } else {
                    &self.part1_md5
                };
                Ok(json_resp(200, json!({"md5": md5})))
            } else if req.url.contains("/api/batch/partcommit") {
                assert!(req.url.contains("uploadid=UP_999"), "url={}", req.url);
                assert!(req.url.contains("path=%2Fbig.bin"), "url={}", req.url);
                self.part_commits.fetch_add(1, Ordering::SeqCst);
                Ok(json_resp(200, json!({"errno": 0})))
            } else if req.url.contains("/api/create") {
                Ok(json_resp(
                    200,
                    json!({"errno": 0, "fs_id": 8888, "path": "/big.bin", "size": 5242880}),
                ))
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
        ) -> bdnd::Result<TransportResponse> {
            panic!("unexpected get_range")
        }
    }

    let p0_md5 = md5_hex_lower(&payload[..4 * 1024 * 1024]).to_string();
    let p1_md5 = md5_hex_lower(&payload[4 * 1024 * 1024..]).to_string();
    let mock = Arc::new(UploadMock {
        fail_part1_once,
        part_commits: Arc::clone(&part_commits),
        uploads_seen: Arc::clone(&uploads_seen),
        part0_md5: p0_md5,
        part1_md5: p1_md5,
    });

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport_arc(mock)
        .retry_policy(NoRetry)
        .checkpointer(JsonFileCheckpointer::new(&cp_dir))
        .build()
        .unwrap();

    let remote = RemotePath::new("/big.bin").unwrap();
    let opts = UploadOptions {
        concurrency: Some(1), // deterministic ordering: part 0 succeeds & checkpoints, part 1 fails
        ..UploadOptions::default()
    };

    // First attempt fails on part 1 after part 0 is checkpointed.
    let err = client
        .transfer()
        .upload_file(&file_path, &remote, &opts)
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Transport(_)));

    // Second attempt resumes from checkpoint and uploads only part 1.
    let report = client
        .transfer()
        .upload_file(&file_path, &remote, &opts)
        .await
        .unwrap();
    assert_eq!(report.fs_id, 8888);
    assert_eq!(report.parts_resumed, 1);
    assert_eq!(report.parts_uploaded, 1);
    assert_eq!(part_commits.load(Ordering::SeqCst), 0);
    assert_eq!(*uploads_seen.lock().await, vec!["0", "1", "1"]);

    // Pre-cancelled token aborts immediately.
    let cancel = CancelToken::new();
    cancel.cancel();
    let cancelled = client
        .transfer()
        .upload_file(
            &file_path,
            &remote,
            &UploadOptions {
                cancel: Some(cancel),
                ..UploadOptions::default()
            },
        )
        .await;
    assert!(matches!(cancelled, Err(Error::Cancelled)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_resume_partcommit_recovery_and_nonfatal_fallback() {
    let dir = std::env::temp_dir().join(format!("bdnd-up-pc-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file_path = dir.join("big_resume.bin");
    // 5 MiB -> 2 chunks (4 MiB + 1 MiB)
    let payload = vec![0x3Cu8; 5 * 1024 * 1024];
    std::fs::write(&file_path, &payload).unwrap();

    let content_md5 = md5_hex_lower(&payload).to_string();
    let p0_md5 = md5_hex_lower(&payload[..4 * 1024 * 1024]).to_string();
    let p1_md5 = md5_hex_lower(&payload[4 * 1024 * 1024..]).to_string();
    let remote = RemotePath::new("/big_resume.bin").unwrap();
    let cp_key = format!("{}:{content_md5}", remote.as_str());
    let crc64: u64 = 0x1_2345_6789;

    struct RecoveryMock {
        partcommit_errno: i64,
        partcommit_body: Arc<Mutex<Option<String>>>,
        uploads_seen: Arc<Mutex<Vec<String>>>,
        part0_md5: String,
        part1_md5: String,
        crc64: u64,
    }
    #[async_trait]
    impl Transport for RecoveryMock {
        async fn send(&self, req: WireRequest) -> bdnd::Result<TransportResponse> {
            if req.url.contains("/api/rapidupload") {
                Ok(json_resp(200, json!({"errno": 404})))
            } else if req.url.contains("/api/batch/getpartlist") {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "part_list": [
                            {
                                "part_id": 0,
                                "part_size": 4 * 1024 * 1024,
                                "part_md5": self.part0_md5,
                                "part_crc32": self.crc64,
                            },
                            {
                                "part_id": 1,
                                "part_size": 1024,
                                "part_md5": self.part1_md5,
                                "part_crc32": 42,
                            }
                        ]
                    }),
                ))
            } else if req.url.contains("/api/batch/partcommit") {
                let (_, body) = req.body_bytes().unwrap();
                *self.partcommit_body.lock().await = Some(String::from_utf8(body).unwrap());
                if self.partcommit_errno == 0 {
                    Ok(json_resp(
                        200,
                        json!({"errno": 0, "data": {"part_list": [0]}}),
                    ))
                } else {
                    Ok(json_resp(200, json!({"errno": self.partcommit_errno})))
                }
            } else if req.url.contains("method=locateupload") {
                Ok(json_resp(
                    200,
                    json!({"host": "c3.pcs.baidu.com", "servers": [{"server": "https://c3.pcs.baidu.com"}]}),
                ))
            } else if req.url.contains("method=upload") {
                let seq = if req.url.contains("partseq=0") {
                    "0"
                } else {
                    "1"
                };
                self.uploads_seen.lock().await.push(seq.to_owned());
                let md5 = if seq == "0" {
                    &self.part0_md5
                } else {
                    &self.part1_md5
                };
                Ok(json_resp(200, json!({"md5": md5})))
            } else if req.url.contains("/api/create") {
                Ok(json_resp(
                    200,
                    json!({"errno": 0, "fs_id": 9001, "path": "/big_resume.bin", "size": 5242880}),
                ))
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
        ) -> bdnd::Result<TransportResponse> {
            panic!("unexpected get_range")
        }
    }

    let seed_cp = UploadCheckpoint {
        remote_path: remote.to_string(),
        file_size: payload.len() as u64,
        chunk_size: 4 * 1024 * 1024,
        upload_id: "UP_RESUME".into(),
        block_list: vec![p0_md5.clone(), p1_md5.clone()],
        completed_parts: BTreeMap::new(),
    };

    // Case A: PartCommit succeeds - full staged part 0 is promoted without re-uploading it,
    // forwarding the server's 64-bit part_crc32 verbatim.
    let cp_dir_a = dir.join("cp_a");
    let cp_a = JsonFileCheckpointer::new(&cp_dir_a);
    cp_a.save_upload(&cp_key, &seed_cp).await.unwrap();
    let pc_body_a = Arc::new(Mutex::new(None));
    let uploads_a = Arc::new(Mutex::new(Vec::new()));
    let client_a = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport_arc(Arc::new(RecoveryMock {
            partcommit_errno: 0,
            partcommit_body: Arc::clone(&pc_body_a),
            uploads_seen: Arc::clone(&uploads_a),
            part0_md5: p0_md5.clone(),
            part1_md5: p1_md5.clone(),
            crc64,
        }))
        .retry_policy(NoRetry)
        .checkpointer(cp_a)
        .build()
        .unwrap();

    let report_a = client_a
        .transfer()
        .upload_file(
            &file_path,
            &remote,
            &UploadOptions {
                concurrency: Some(1),
                ..UploadOptions::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(report_a.fs_id, 9001);
    assert_eq!(report_a.parts_resumed, 1);
    assert_eq!(report_a.parts_uploaded, 1);
    assert_eq!(*uploads_a.lock().await, vec!["1"]);
    let body_a = pc_body_a.lock().await.clone().unwrap();
    assert!(
        body_a.contains(&crc64.to_string()),
        "expected 64-bit part_crc32 {crc64} in partcommit body: {body_a}"
    );

    // Case B: PartCommit returns errno=31359 - non-fatal fallback re-uploads both parts cleanly.
    let cp_dir_b = dir.join("cp_b");
    let cp_b = JsonFileCheckpointer::new(&cp_dir_b);
    cp_b.save_upload(&cp_key, &seed_cp).await.unwrap();
    let pc_body_b = Arc::new(Mutex::new(None));
    let uploads_b = Arc::new(Mutex::new(Vec::new()));
    let client_b = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport_arc(Arc::new(RecoveryMock {
            partcommit_errno: 31359,
            partcommit_body: Arc::clone(&pc_body_b),
            uploads_seen: Arc::clone(&uploads_b),
            part0_md5: p0_md5,
            part1_md5: p1_md5,
            crc64,
        }))
        .retry_policy(NoRetry)
        .checkpointer(cp_b)
        .build()
        .unwrap();

    let report_b = client_b
        .transfer()
        .upload_file(
            &file_path,
            &remote,
            &UploadOptions {
                concurrency: Some(1),
                ..UploadOptions::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(report_b.fs_id, 9001);
    assert_eq!(report_b.parts_resumed, 0);
    assert_eq!(report_b.parts_uploaded, 2);
    assert_eq!(*uploads_b.lock().await, vec!["0", "1"]);
    assert!(pc_body_b.lock().await.is_some());

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_encrypted_download_with_mirror_fallback_and_unaligned_range() {
    let dir = std::env::temp_dir().join(format!("bdnd-dl-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out_file = dir.join("secret.bin");

    let slice_size = 64usize;
    let plain: Vec<u8> = (0u8..=255).cycle().take(200).collect();
    let plain_md5 = md5_hex_lower(&plain).to_string();
    let key_seed = "test_key_seed";
    let iv_seed = "test_iv_seed";
    let cipher_bytes = Arc::new(encrypt_slices(key_seed, iv_seed, slice_size, &plain));

    struct DownloadMock {
        cipher_bytes: Arc<Vec<u8>>,
        plain_md5: String,
        size: u64,
        slice_size: usize,
        key_seed: String,
        iv_seed: String,
    }
    #[async_trait]
    impl Transport for DownloadMock {
        async fn send(&self, req: WireRequest) -> bdnd::Result<TransportResponse> {
            if req.url.contains("/api/filemetas") {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "info": [{
                            "fs_id": 55,
                            "path": "/secret.bin",
                            "size": self.size,
                            "md5": self.plain_md5
                        }]
                    }),
                ))
            } else if req.url.contains("method=locatedownload") {
                assert!(req.url.contains("dsize="), "url={}", req.url);
                assert!(req.url.contains("psign="), "url={}", req.url);
                Ok(json_resp(
                    200,
                    json!({
                        "urls": [
                            {"url": "https://dead-mirror.example/file", "rank": 0, "encrypt": 1},
                            {"url": "https://good-mirror.example/file", "rank": 1, "encrypt": 1}
                        ],
                        "encrypt_key": {
                            "key": self.key_seed,
                            "algorithm_iv": self.iv_seed,
                            "algorithm_mode": "CTR",
                            "algorithm_bit": 128,
                            "slice_size": self.slice_size
                        }
                    }),
                ))
            } else {
                panic!("unexpected URL: {}", req.url)
            }
        }

        async fn get_range(
            &self,
            url: &str,
            _user_agent: &str,
            start: u64,
            end: u64,
            _extra_headers: &[(String, String)],
        ) -> bdnd::Result<TransportResponse> {
            if url.contains("dead-mirror") {
                return Ok(json_resp(503, json!({"error": "edge unavailable"})));
            }
            let slice = &self.cipher_bytes[start as usize..=end as usize];
            Ok(TransportResponse {
                status: 206,
                headers: HeaderMap::new(),
                body: Bytes::copy_from_slice(slice),
            })
        }
    }

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .eck(1)
        .retry_policy(NoRetry)
        .transport(DownloadMock {
            cipher_bytes,
            plain_md5,
            size: plain.len() as u64,
            slice_size,
            key_seed: key_seed.into(),
            iv_seed: iv_seed.into(),
        })
        .build()
        .unwrap();

    let remote = RemotePath::new("/secret.bin").unwrap();
    let fallback_seen = Arc::new(AtomicBool::new(false));
    let fb_clone = Arc::clone(&fallback_seen);

    let report = client
        .transfer()
        .download_file(
            &remote,
            &out_file,
            &DownloadOptions {
                chunk_size: Some(64),
                concurrency: Some(2),
                observer: Arc::new(observer_fn(move |ev| {
                    if matches!(ev, TransferEvent::DownloadMirrorFallback { .. }) {
                        fb_clone.store(true, Ordering::SeqCst);
                    }
                })),
                ..DownloadOptions::default()
            },
        )
        .await
        .unwrap();

    assert!(report.encrypted);
    assert!(report.md5_verified);
    assert!(fallback_seen.load(Ordering::SeqCst));
    assert_eq!(std::fs::read(&out_file).unwrap(), plain);

    // Unaligned slice crossing slice boundary [50, 110).
    let partial = client
        .transfer()
        .download_range(&remote, 50, 60, &DownloadOptions::default())
        .await
        .unwrap();
    assert_eq!(partial, &plain[50..110]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_precreate_return_type_2_skips_create_commit() {
    struct PrecreateRapidMock;
    #[async_trait]
    impl Transport for PrecreateRapidMock {
        async fn send(&self, req: WireRequest) -> bdnd::Result<TransportResponse> {
            if req.url.contains("/api/rapidupload") {
                let (_, body) = req.body_bytes().unwrap();
                let s = String::from_utf8_lossy(&body);
                assert!(s.contains("data_time="), "body={s}");
                assert!(s.contains("data_offset="), "body={s}");
                assert!(s.contains("data_length="), "body={s}");
                assert!(s.contains("data_content="), "body={s}");
                Ok(json_resp(200, json!({"errno": 404})))
            } else if req.url.contains("/api/precreate") {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "return_type": 2,
                        "block_list": null,
                        "info": {"fs_id": "7777", "path": "/instant.bin", "md5": "00112233445566778899aabbccddeeff"}
                    }),
                ))
            } else {
                panic!("unexpected URL (should skip /api/create): {}", req.url)
            }
        }
        async fn get_range(
            &self,
            _: &str,
            _: &str,
            _: u64,
            _: u64,
            _: &[(String, String)],
        ) -> bdnd::Result<TransportResponse> {
            panic!("unexpected get_range")
        }
    }

    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .transport(PrecreateRapidMock)
        .build()
        .unwrap();

    let report = client
        .transfer()
        .upload_bytes(
            b"precreate rapid payload",
            &RemotePath::new("/instant.bin").unwrap(),
            &UploadOptions::default(),
        )
        .await
        .unwrap();
    assert!(report.rapid);
    assert_eq!(report.fs_id, 7777);
    assert_eq!(report.path, "/instant.bin");
    assert_eq!(report.parts_uploaded, 0);
}

fn encode_baidu_md5_for_test(plain: &str) -> String {
    let b = plain.as_bytes();
    assert_eq!(b.len(), 32);
    let hex_val = |c: u8| -> u8 {
        let l = c.to_ascii_lowercase();
        if l.is_ascii_digit() {
            l - b'0'
        } else {
            l - b'a' + 10
        }
    };
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut swapped = [0u8; 32];
    let mut pos = 0;
    for range in [8..16, 0..8, 24..32, 16..24] {
        for i in range {
            swapped[pos] = hex_val(b[i]);
            pos += 1;
        }
    }
    let mut out = String::with_capacity(32);
    for (i, &n) in swapped.iter().enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        let x = n ^ ((i as u8) & 0x0F);
        if i == 9 {
            out.push((b'g' + x) as char);
        } else {
            out.push(HEX[usize::from(x)] as char);
        }
    }
    out
}

#[tokio::test]
async fn test_download_verifies_obfuscated_baidu_md5_and_catches_corruption() {
    let dir = std::env::temp_dir().join(format!("bdnd-dl-obf-md5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let plain = Arc::new(b"test_test123_example_4_baidu_obfuscated_md5_bytes".to_vec());
    let plain_md5 = md5_hex_lower(&plain).to_string();
    let obf_md5 = encode_baidu_md5_for_test(&plain_md5);
    assert_ne!(obf_md5, plain_md5);

    struct ObfMd5Mock {
        body: Arc<Vec<u8>>,
        obf_md5: String,
        size: u64,
        corrupt: Arc<AtomicBool>,
    }
    #[async_trait]
    impl Transport for ObfMd5Mock {
        async fn send(&self, req: WireRequest) -> bdnd::Result<TransportResponse> {
            if req.url.contains("/api/filemetas") {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "info": [{
                            "fs_id": 101,
                            "path": "/example_4.txt",
                            "size": self.size,
                            "md5": self.obf_md5
                        }]
                    }),
                ))
            } else if req.url.contains("method=locatedownload") {
                Ok(json_resp(
                    200,
                    json!({"urls": [{"url": "https://cdn.example/file", "rank": 0, "encrypt": 0}]}),
                ))
            } else {
                panic!("unexpected URL: {}", req.url)
            }
        }
        async fn get_range(
            &self,
            _: &str,
            _: &str,
            start: u64,
            end: u64,
            _: &[(String, String)],
        ) -> bdnd::Result<TransportResponse> {
            let mut slice = self.body[start as usize..=end as usize].to_vec();
            if self.corrupt.load(Ordering::SeqCst) {
                slice[0] ^= 0xFF;
            }
            Ok(TransportResponse {
                status: 206,
                headers: HeaderMap::new(),
                body: Bytes::from(slice),
            })
        }
    }

    let corrupt = Arc::new(AtomicBool::new(false));
    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .retry_policy(NoRetry)
        .transport(ObfMd5Mock {
            body: Arc::clone(&plain),
            obf_md5,
            size: plain.len() as u64,
            corrupt: Arc::clone(&corrupt),
        })
        .build()
        .unwrap();

    let remote = RemotePath::new("/example_4.txt").unwrap();
    let ok_path = dir.join("ok.txt");
    let report = client
        .transfer()
        .download_file(&remote, &ok_path, &DownloadOptions::default())
        .await
        .unwrap();
    assert!(report.md5_verified);
    assert_eq!(std::fs::read(&ok_path).unwrap(), *plain);

    // Corrupted bytes must still fail with ChecksumMismatch reporting the DECODED expected MD5.
    corrupt.store(true, Ordering::SeqCst);
    let bad_path = dir.join("bad.txt");
    let err = client
        .transfer()
        .download_file(&remote, &bad_path, &DownloadOptions::default())
        .await
        .unwrap_err();
    match err {
        Error::ChecksumMismatch {
            expected, actual, ..
        } => {
            assert_eq!(expected, plain_md5);
            assert_ne!(actual, plain_md5);
        }
        other => panic!("expected ChecksumMismatch, got {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn test_download_verifies_multichunk_composite_block_hash() {
    let dir = std::env::temp_dir().join(format!("bdnd-dl-multichunk-md5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let chunk0_len = 4 * 1024 * 1024;
    let total_len = chunk0_len + 1024;
    let mut data = vec![0x11u8; total_len];
    for (i, b) in data[chunk0_len..].iter_mut().enumerate() {
        *b = (i % 251) as u8;
    }
    let payload = Arc::new(data);
    let b0 = md5_hex_lower(&payload[..chunk0_len]).to_string();
    let b1 = md5_hex_lower(&payload[chunk0_len..]).to_string();
    let composite = md5_hex_lower(format!("{b0}{b1}").as_bytes()).to_string();
    let obf_composite = encode_baidu_md5_for_test(&composite);

    struct MultiChunkMock {
        body: Arc<Vec<u8>>,
        obf_md5: String,
        blocks: Vec<String>,
        corrupt_chunk1: Arc<AtomicBool>,
    }
    #[async_trait]
    impl Transport for MultiChunkMock {
        async fn send(&self, req: WireRequest) -> bdnd::Result<TransportResponse> {
            if req.url.contains("/api/filemetas") {
                Ok(json_resp(
                    200,
                    json!({
                        "errno": 0,
                        "info": [{
                            "fs_id": 202,
                            "path": "/big_composite.bin",
                            "size": self.body.len() as u64,
                            "md5": self.obf_md5,
                            "block_list": self.blocks
                        }]
                    }),
                ))
            } else if req.url.contains("method=locatedownload") {
                Ok(json_resp(
                    200,
                    json!({"urls": [{"url": "https://cdn.example/big", "rank": 0, "encrypt": 0}]}),
                ))
            } else {
                panic!("unexpected URL: {}", req.url)
            }
        }
        async fn get_range(
            &self,
            _: &str,
            _: &str,
            start: u64,
            end: u64,
            _: &[(String, String)],
        ) -> bdnd::Result<TransportResponse> {
            let mut slice = self.body[start as usize..=end as usize].to_vec();
            let chunk0_end = 4 * 1024 * 1024u64;
            if self.corrupt_chunk1.load(Ordering::SeqCst) && end >= chunk0_end {
                let idx = (chunk0_end.saturating_sub(start)) as usize;
                slice[idx] ^= 0xAA;
            }
            Ok(TransportResponse {
                status: 206,
                headers: HeaderMap::new(),
                body: Bytes::from(slice),
            })
        }
    }

    let corrupt_chunk1 = Arc::new(AtomicBool::new(false));
    let client = Bdnd::builder()
        .devuid(test_devuid())
        .session(test_session())
        .retry_policy(NoRetry)
        .transport(MultiChunkMock {
            body: Arc::clone(&payload),
            obf_md5: obf_composite,
            blocks: vec![b0, b1.clone()],
            corrupt_chunk1: Arc::clone(&corrupt_chunk1),
        })
        .build()
        .unwrap();

    let remote = RemotePath::new("/big_composite.bin").unwrap();
    let ok_path = dir.join("ok.bin");
    let report = client
        .transfer()
        .download_file(&remote, &ok_path, &DownloadOptions::default())
        .await
        .unwrap();
    assert!(report.md5_verified);

    corrupt_chunk1.store(true, Ordering::SeqCst);
    let bad_path = dir.join("bad.bin");
    let err = client
        .transfer()
        .download_file(&remote, &bad_path, &DownloadOptions::default())
        .await
        .unwrap_err();
    match err {
        Error::ChecksumMismatch {
            label, expected, ..
        } => {
            assert!(label.contains("block 1"), "label={label}");
            assert_eq!(expected, b1);
        }
        other => panic!("expected ChecksumMismatch, got {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}
