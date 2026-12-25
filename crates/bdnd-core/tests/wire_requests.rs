//! Deterministic wire-request verification tests across all transport profiles.

use bdnd_core::api::auth::{BdussLogin, OAuthToken, PanToken, PassportAuth};
use bdnd_core::api::cloud_dl::CloudDlGprogress;
use bdnd_core::api::config::{
    DiskApiTimestampGet, HttpDnsResolve, P2pProbeIpv6Addr, XpanFxProduct,
};
use bdnd_core::api::download::{LocateDownload, PcsThumbnailGenerate};
use bdnd_core::api::dss::DssCollaborativePushReport;
use bdnd_core::api::enterprise::{
    ApaasTranscodingFileItem, ApaasTranscodingFsidItem, EnterpriseApaasTranscodingFiles,
    EnterpriseApaasTranscodingProcess, EnterpriseApaasTranscodingStart, EnterpriseRapidUpload,
};
use bdnd_core::api::fs::{SearchFiles, UniSearch};
use bdnd_core::api::media::{VideoWallFileInfo, VideoWallManageStart};
use bdnd_core::api::ostp::OstpPrecreate;
use bdnd_core::api::sync::{EntWorkspaceSyncSet, WorkspaceGetMetaInfo, WorkspaceMetaInfoItem};
use bdnd_core::api::tickets::{QuerySpeedupTickets, ThirdTicketCreate};
use bdnd_core::api::upload::{GetPartList, PartCommit, PartCommitEntry, Superfile2Upload};
use bdnd_core::crypto::{DevUid, PcGuid, uid_to_uk};
use bdnd_core::profile::{ClientConfig, TransportProfile};
use bdnd_core::session::{NetdiskCookies, SessionState};
use bdnd_core::types::{AppId, HexMd5Lower, Platform, RemotePath, UploadRtype, VipType};
use bdnd_core::{Endpoint, RequestBody};
use http::Method;

fn fixture_config_and_session() -> (ClientConfig, SessionState) {
    let guid = PcGuid {
        cpu: "0".into(),
        disk: "0".into(),
        mac: "001122334455".into(),
        vol: "1A2B3C4D".into(),
    };
    let devuid = DevUid::generate("A1B2C3D4E5F6478990123456789ABCDE", &guid).unwrap();
    let cfg = ClientConfig::windows_default(devuid);
    let uid = 1_234_567_890;
    let session = SessionState::personal_with_uid(
        NetdiskCookies {
            bduss: "EXAMPLE_BDUSS_VALUE".into(),
            stoken: "EXAMPLE_STOKEN_VALUE".into(),
        },
        uid_to_uk(uid),
        uid,
        "EXAMPLE_BDSTOKEN",
        "example_session_sign_key",
        VipType::Normal,
        0,
    );
    (cfg, session)
}

#[test]
fn test_search_files_wire_request_encoding_and_signing() {
    let (cfg, session) = fixture_config_and_session();
    let ep = SearchFiles {
        keyword: "test report".into(),
        dir: Some(RemotePath::new("/My Docs").unwrap()),
        recursion: true,
        page: 1,
        num: 50,
        category: None,
    };

    let wire = ep
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();

    assert_eq!(wire.method, Method::GET);
    assert!(wire.url.starts_with("https://pan.baidu.com/api/search?"));
    assert!(
        wire.url
            .contains("recursion=1&key=test%20report&page=1&num=50&dir=%2FMy%20Docs")
    );
    assert!(
        wire.url
            .contains("rand=fe41e1f626ddd73b6b1a354f4ea5ecbafa8b6c99")
    );
    assert!(
        wire.url
            .contains("rand2=e31df5cc884c567c96cf01334821a2d871e20703")
    );
    assert!(wire.url.contains("logid=MTcwMDAwMDAwMCwxMjM0NTY%3D"));
    assert!(wire.headers.iter().any(
        |(k, v)| k == "Cookie" && v == "BDUSS=EXAMPLE_BDUSS_VALUE;STOKEN=EXAMPLE_STOKEN_VALUE"
    ));
    assert!(wire.headers.iter().any(|(k, v)| k == "User-Agent"
        && v == "netdisk;8.11.2.101;PC;PC-Windows;10.0.22631;WindowsBaiduYunGuanJia"));
}

#[test]
fn test_locatedownload_kernel_profile_wire_request() {
    let (cfg, mut session) = fixture_config_and_session();
    let ep = LocateDownload::personal(RemotePath::new("/video/clip.mp4").unwrap(), 1);
    let wire = ep
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 1)
        .unwrap();

    assert_eq!(wire.method, Method::POST);
    assert_eq!(
        wire.body_bytes(),
        Some(("application/x-www-form-urlencoded", b" ".to_vec()))
    );
    assert!(
        wire.url
            .starts_with("https://d.pcs.baidu.com/rest/2.0/pcs/file?")
    );
    // Query keys are sorted lexicographically and end with psign.
    assert!(
        wire.url
            .contains("app_id=250528&channel=0&check_blue=1&clienttype=8")
    );
    assert!(wire.url.contains("method=locatedownload"));
    assert!(wire.url.contains("path=%2Fvideo%2Fclip.mp4"));
    assert!(wire.url.contains("version=3.0.20.234"));
    assert!(
        wire.url
            .contains("rand=fe41e1f626ddd73b6b1a354f4ea5ecbafa8b6c99")
    );
    assert!(wire.url.contains("version_app=8.11.2.101"));
    assert!(wire.url.contains("&psign="));
    assert!(wire.headers.iter().any(
        |(k, v)| k == "Cookie" && v == "BDUSS=EXAMPLE_BDUSS_VALUE;STOKEN=EXAMPLE_STOKEN_VALUE"
    ));
    assert!(wire.headers.iter().any(|(k, v)| k == "User-Agent"
        && v == "netdisk;P2SP;3.0.20.234;netdisk;8.11.2.101;PC;PC-Windows;10.0.22631;WindowsBaiduYunGuanJia"));

    // Empty sign_key omits rand while still computing psign.
    session.sign_key.clear();
    let wire_empty = ep
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 1)
        .unwrap();
    assert!(!wire_empty.url.contains("&rand="));
    assert!(wire_empty.url.contains("&psign="));
}

#[test]
fn test_passport_auth_wire_request() {
    let (cfg, _) = fixture_config_and_session();
    let ep = PassportAuth::netdisk("EXAMPLE_BDUSS_VALUE", "EXAMPLE_PTOKEN");
    let wire = ep.build_wire_request(&cfg, None, 1_700_000_000, 0).unwrap();

    assert_eq!(wire.method, Method::POST);
    assert_eq!(wire.url, "https://passport.baidu.com/v3/login/api/auth");
    assert!(
        wire.headers
            .iter()
            .any(|(k, v)| k == "User-Agent" && v == "ie; windowsSdk")
    );
    assert!(
        wire.headers
            .iter()
            .any(|(k, v)| k == "Cookie" && v == "BDUSS=EXAMPLE_BDUSS_VALUE")
    );
    let (ct, body) = wire.body_bytes().unwrap();
    assert_eq!(ct, "application/x-www-form-urlencoded");
    let body_str = String::from_utf8(body).unwrap();
    assert!(body_str.contains("sig=f848ecf7add9c4ff58342d9b51e3d0fc"));
}

#[test]
fn test_decompiled_wire_fixes_share_clouddl_tickets_and_non_windows_ua() {
    use bdnd_core::api::cloud_dl::CloudDlAddTask;
    use bdnd_core::api::share::{ShareList, ShareSet, ShareTransfer};
    use bdnd_core::api::tickets::MembershipUserQuery;
    use bdnd_core::types::{AsyncMode, OnDup, SharePeriod};

    let (mut cfg, session) = fixture_config_and_session();

    // Non-Windows UA uses UniBaiduYunGuanJia
    cfg.platform = Platform::Mac;
    assert!(
        TransportProfile::PanDesktop
            .user_agent(&cfg)
            .ends_with(";UniBaiduYunGuanJia")
    );
    assert!(
        TransportProfile::PcsKernel
            .user_agent(&cfg)
            .ends_with(";UniBaiduYunGuanJia")
    );
    cfg.platform = Platform::Windows;

    // ShareSet uses /share/pset
    let ss = ShareSet {
        fid_list: vec![1, 2],
        pwd: "abcd".into(),
        period: SharePeriod::SevenDays,
        public: false,
        view_cnt: None,
    };
    let w_ss = ss
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 1)
        .unwrap();
    assert!(w_ss.url.starts_with("https://pan.baidu.com/share/pset?"));

    // ShareList single-decodes pre-encoded sekey and merges BDCLND cookie
    let sl = ShareList {
        shareid: 1,
        uk: 2,
        dir: None,
        page: 1,
        num: 20,
        sekey: Some("abc%2Bdef%2Fghi%3D".into()),
    };
    let w_sl = sl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 1)
        .unwrap();
    assert!(w_sl.url.contains("sekey=abc%2Bdef%2Fghi%3D"));
    assert!(!w_sl.url.contains("%252B"));
    assert!(
        w_sl.headers
            .iter()
            .any(|(k, v)| k == "Cookie" && v.contains("BDCLND=abc%2Bdef%2Fghi%3D"))
    );

    // ShareTransfer includes bdstoken and single-decodes sekey
    let st = ShareTransfer {
        shareid: 1,
        from_uk: 2,
        force: false,
        sekey: Some("abc%2Bdef".into()),
        fsidlist: vec![9],
        dest_path: RemotePath::root(),
        ondup: OnDup::NewCopy,
        async_mode: AsyncMode::Adaptive,
    };
    let w_st = st
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 1)
        .unwrap();
    assert!(w_st.url.contains("bdstoken=EXAMPLE_BDSTOKEN"));
    assert!(w_st.url.contains("sekey=abc%2Bdef"));

    // CloudDlAddTask includes app_id=250528
    let cd = CloudDlAddTask {
        source_url: "https://example.com/a.bin".into(),
        save_path: RemotePath::root(),
        selected_idx: None,
        file_sha1: None,
    };
    let w_cd = cd
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 1)
        .unwrap();
    assert!(w_cd.url.contains("app_id=250528"));

    // MembershipUserQuery includes business_channel=netdisk&need_privilege=1
    let mq = MembershipUserQuery;
    let w_mq = mq
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 1)
        .unwrap();
    assert!(w_mq.url.contains("business_channel=netdisk"));
    assert!(w_mq.url.contains("need_privilege=1"));
}

#[test]
fn test_ticket_query_and_thirdcreate_wire_requests() {
    let (cfg, session) = fixture_config_and_session();
    let q = QuerySpeedupTickets {
        vip_type: VipType::Normal,
    };
    let wire = q
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(wire.method, Method::POST);
    assert!(
        wire.url
            .contains("/rest/2.0/membership/priviledge?method=query&type=16&")
    );
    assert_eq!(
        wire.body,
        RequestBody::Form(vec![("vip_type".into(), "0".into())])
    );

    let tc = ThirdTicketCreate {
        thirdticket_ak: "EXAMPLE_AK".into(),
        thirdticket_secret_key: "EXAMPLE_SECRET".into(),
        timestamp: 1_700_000_000,
        json_body: serde_json::json!({}),
    };
    let wire2 = tc
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(wire2.method, Method::POST);
    assert!(wire2.url.contains(
        "/rest/2.0/mirror/ticket/thirdcreate?scene=pcvideo&timestamp=1700000000&sign=1d90d02671ba8c9758db09ff579a9bd45f4632cd"
    ));
    assert!(
        wire2
            .headers
            .iter()
            .any(|(k, v)| k == "Content-Type" && v == "application/json")
    );
}

#[test]
fn test_external_profile_never_leaks_cookies_or_desktop_signing() {
    let (cfg, session) = fixture_config_and_session();

    let oauth = OAuthToken {
        client_id: "cid_123".into(),
        client_secret: "csec_123".into(),
    };
    let w_oauth = oauth
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_oauth.url, "https://openapi.baidu.com/oauth/2.0/token");
    assert!(!w_oauth.headers.iter().any(|(k, _)| k == "Cookie"));
    assert!(!w_oauth.url.contains("rand="));
    assert!(!w_oauth.url.contains("rand2="));

    let dns = HttpDnsResolve {
        dn: "pan.baidu.com".into(),
        account_id: "10001".into(),
        t: 1_700_000_000,
        sign: "example_sign".into(),
    };
    let w_dns = dns
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_dns
            .url
            .starts_with("https://httpsdns.baidu.com/v4/resolve?")
    );
    assert!(!w_dns.headers.iter().any(|(k, _)| k == "Cookie"));
    assert!(!w_dns.url.contains("rand="));

    let probe = P2pProbeIpv6Addr;
    let w_probe = probe
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(
        w_probe.url,
        "http://pop.pcsnetwork.netdisk.baidu.com/pop/probe_v6_addr"
    );
    assert!(!w_probe.headers.iter().any(|(k, _)| k == "Cookie"));
    assert!(!w_probe.url.contains("rand="));

    let ts = DiskApiTimestampGet;
    let w_ts = ts
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(
        w_ts.url,
        "https://diskapi.baidu.com/rest/2.0/netdisk/timestamp?method=get"
    );
    assert!(!w_ts.headers.iter().any(|(k, _)| k == "Cookie"));
}

#[test]
fn test_ida_verified_signing_and_wire_framing() {
    let (cfg, session) = fixture_config_and_session();

    // 1. XPAN FX Product signing
    let fx = XpanFxProduct {
        method: "obtain".into(),
        timestamp: 1_700_000_000,
        fx_uk: 1_234_567_890,
        scene_id: "scene_001".into(),
    };
    let w_fx = fx
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    let (_, fx_body) = w_fx.body_bytes().unwrap();
    let fx_body_str = String::from_utf8(fx_body).unwrap();
    assert!(fx_body_str.contains("bussid=10"));
    assert!(fx_body_str.contains("sign=d5772a4c9081d84c823284ad2e3630f3"));

    // 2. VideoWall scrape signing
    let vw = VideoWallManageStart {
        source_type: 1,
        timestamp: 1_700_000_000,
        fileinfolist: vec![VideoWallFileInfo {
            path: RemotePath::new("/My Docs/clip.mp4").unwrap(),
            duration: "3600".into(),
            fsid: "100200300".into(),
        }],
    };
    let w_vw = vw
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(w_vw.url.contains(
        "/videowall/manage/start?type=2&source_type=1&timestamp=1700000000&sign=1435e922b79399b3d2709381d01e049c"
    ));

    // 3. DSS collaborative push signing
    let dss = DssCollaborativePushReport {
        device_id: "dev_987654".into(),
        device_token: "tok_abcdef".into(),
        is_login: true,
        st: 1_700_000_000,
        channel: "pc".into(),
    };
    let w_dss = dss
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    let (_, dss_body) = w_dss.body_bytes().unwrap();
    let dss_body_str = String::from_utf8(dss_body).unwrap();
    assert!(dss_body_str.contains("behavior=login"));
    assert!(dss_body_str.contains("sign=ec96650b3aadd6d65550fe685e5629af"));

    // 4. CloudDlGprogress: btih in query, select_idx in POST form
    let gp = CloudDlGprogress {
        app_id: AppId::Personal,
        btih: "0123456789abcdef0123456789abcdef01234567".into(),
        select_idx: "1,3".into(),
    };
    let w_gp = gp
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_gp.method, Method::POST);
    assert!(w_gp.url.contains(
        "/rest/2.0/services/cloud_dl?method=gprogress&app_id=250528&btih=0123456789abcdef0123456789abcdef01234567"
    ));
    let (_, gp_body) = w_gp.body_bytes().unwrap();
    assert_eq!(String::from_utf8(gp_body).unwrap(), "select_idx=1%2C3");

    // 5. PanToken: POST form u=...
    let pt = PanToken {
        u: "https://pan.baidu.com/disk/main".into(),
    };
    let w_pt = pt
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_pt.method, Method::POST);
    assert!(w_pt.url.starts_with("https://pan.baidu.com/api/pantoken?"));
    let (_, pt_body) = w_pt.body_bytes().unwrap();
    assert_eq!(
        String::from_utf8(pt_body).unwrap(),
        "u=https%3A%2F%2Fpan.baidu.com%2Fdisk%2Fmain"
    );

    // 6. PcsThumbnailGenerate host override -> pcsdata.baidu.com (sorted query + psign)
    let thumb = PcsThumbnailGenerate {
        app_id: AppId::Personal,
        path: RemotePath::new("/My Docs/photo.jpg").unwrap(),
        width: 256,
        height: 256,
        quality: 90,
        cid: None,
    };
    let w_thumb = thumb
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_thumb
            .url
            .starts_with("https://pcsdata.baidu.com/rest/2.0/pcs/thumbnail?")
    );
    assert!(w_thumb.url.contains("app_id=250528"));
    assert!(w_thumb.url.contains("method=generate"));
    assert!(w_thumb.url.contains("&psign="));

    // 7. Enterprise & OSTP upload variants (bnusdk.dll)
    let md5 = HexMd5Lower::new("d41d8cd98f00b204e9800998ecf8427e").unwrap();
    let ent_ru = EnterpriseRapidUpload {
        cid: "998877".into(),
        path: RemotePath::new("/Team/spec.pdf").unwrap(),
        content_length: 1024,
        content_md5: md5.clone(),
        slice_md5: md5.clone(),
        rtype: UploadRtype::Rename,
        local_ctime: None,
        local_mtime: None,
    };
    let w_ent_ru = ent_ru
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_ent_ru
            .url
            .contains("/mid_enterprise_v2/api/rapidupload?app_id=24029990&cid=998877")
    );

    let ostp_pre = OstpPrecreate {
        path: RemotePath::new("/Shared/doc.pdf").unwrap(),
        size: 4096,
        isdir: false,
        rtype: UploadRtype::Rename,
        block_list: vec![md5.clone()],
        content_md5: None,
        slice_md5: None,
        local_ctime: None,
        local_mtime: None,
    };
    let w_ostp_pre = ostp_pre
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_ostp_pre
            .url
            .contains("/api/ostp/file/upload/precreate?app_id=118511220")
    );

    // 8. BdussLogin query params (logonbd.dll @ 0x1803792e0)
    let bl = BdussLogin {
        bduss: "TICKET_V".into(),
    };
    let w_bl = bl.build_wire_request(&cfg, None, 1_700_000_000, 0).unwrap();
    assert_eq!(
        w_bl.url,
        "https://passport.baidu.com/v2/api/bdusslogin?bduss=TICKET_V&callback=&tpl=netdisk&clientfrom=winsdk&client=windows&apiver=v3&display=pcsdk"
    );

    // 9. Superfile2Upload, PartCommit, and GetPartList (bnusdk.dll @ 0x18028f970, 0x18028d430, 0x18028d9a0)
    let sf2 = Superfile2Upload {
        server_origin: None,
        host_header: Some("c3.pcs.baidu.com".into()),
        app_id: AppId::Personal,
        path: RemotePath::new("/My Docs/report.pdf").unwrap(),
        uploadid: "UP_1".into(),
        partseq: 1,
        partoffset: 4_194_304,
        chunk_bytes: vec![1, 2, 3, 4],
    };
    let w_sf2 = sf2
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(w_sf2.url.contains(
        "/rest/2.0/pcs/superfile2?method=upload&path=%2FMy%20Docs%2Freport.pdf&uploadid=UP_1&partseq=1&partoffset=4194304&x-enable-resume=1&app_id=250528"
    ));
    assert!(
        w_sf2
            .url
            .contains("&rand=fe41e1f626ddd73b6b1a354f4ea5ecbafa8b6c99")
    );
    assert!(
        w_sf2
            .url
            .contains("&rand2=e31df5cc884c567c96cf01334821a2d871e20703")
    );
    assert!(!w_sf2.url.contains("win64="));
    assert!(!w_sf2.url.contains("vip_level="));
    assert!(
        w_sf2
            .headers
            .iter()
            .any(|(k, v)| k == "Host" && v == "c3.pcs.baidu.com")
    );
    let (sf2_ct, sf2_body) = w_sf2.body_bytes().unwrap();
    assert!(sf2_ct.starts_with("multipart/form-data; boundary="));
    assert!(
        String::from_utf8_lossy(&sf2_body)
            .contains("Content-Disposition: form-data; name=\"filename\"; filename=\"name\"")
    );

    let pc = PartCommit {
        path: RemotePath::new("/My Docs/report.pdf").unwrap(),
        uploadid: "UP_1".into(),
        part_info: vec![PartCommitEntry {
            part_id: 1,
            part_size: 4_194_304,
            part_md5: md5,
            part_crc32: 123_456_789u64,
        }],
    };
    let w_pc = pc
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_pc.url
            .starts_with("https://pan.baidu.com/api/batch/partcommit?uploadid=UP_1&path=%2FMy%20Docs%2Freport.pdf&x-enable-resume=1&")
    );
    let (_, pc_body) = w_pc.body_bytes().unwrap();
    let pc_body_str = String::from_utf8(pc_body).unwrap();
    assert!(pc_body_str.starts_with("part_info="));
    assert!(pc_body_str.contains("part_crc32"));
    let pc_resp: bdnd_core::api::upload::PartCommitResponse =
        serde_json::from_str(r#"{"errno":0,"data":{"part_list":[1]}}"#).unwrap();
    assert_eq!(pc_resp.errno, 0);
    assert_eq!(
        pc_resp.data.as_ref().map(|d| d.part_list.as_slice()),
        Some(&[1][..])
    );

    let gpl = GetPartList {
        path: RemotePath::new("/My Docs/report.pdf").unwrap(),
        uploadid: "UP_1".into(),
        part_list: vec![0, 1],
    };
    let w_gpl = gpl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_gpl.method, Method::POST);
    assert!(
        w_gpl
            .url
            .starts_with("https://pan.baidu.com/api/batch/getpartlist?")
    );
    let (_, gpl_body) = w_gpl.body_bytes().unwrap();
    let gpl_body_str = String::from_utf8(gpl_body).unwrap();
    assert!(gpl_body_str.contains("part_list=%5B0%2C1%5D"));
    assert!(gpl_body_str.contains("method=post"));

    // 10. UniSearch: POST + application/json (browserengine.dll @ 0x1804a6ad0, 0x1804a68e0)
    let us = UniSearch {
        query: "quarterly plan".into(),
        cid: "0".into(),
        auto: 1,
        app_id: AppId::Personal,
        dir: None,
        category: None,
        dirs: None,
        is_share: false,
    };
    let w_us = us
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_us.method, Method::POST);
    assert!(
        w_us.headers
            .iter()
            .any(|(k, v)| k == "Content-Type" && v == "application/json")
    );
    let (_, us_body) = w_us.body_bytes().unwrap();
    assert_eq!(String::from_utf8(us_body).unwrap(), r#"{"is_share":false}"#);

    // 11. Enterprise APAAS transcoding: POST + application/json (EntBaiduNetdiskImageViewer.exe)
    let ts_start = EnterpriseApaasTranscodingStart {
        cid: "998877".into(),
        service_id: 0,
        conv_type: 1,
        file_list: vec![ApaasTranscodingFsidItem { fsid: 100_200_300 }],
    };
    let w_ts = ts_start
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_ts.headers
            .iter()
            .any(|(k, v)| k == "Content-Type" && v == "application/json")
    );
    let ts_files = EnterpriseApaasTranscodingFiles {
        cid: "998877".into(),
        files: vec![ApaasTranscodingFileItem {
            fsid: 100_200_300,
            convert_type: 1,
        }],
    };
    assert!(matches!(
        ts_files
            .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
            .unwrap()
            .body,
        RequestBody::Json(_)
    ));
    let ts_proc = EnterpriseApaasTranscodingProcess {
        cid: "998877".into(),
        taskids: vec!["100001".into()],
    };
    assert!(matches!(
        ts_proc
            .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
            .unwrap()
            .body,
        RequestBody::Json(_)
    ));

    // 12. EntSyncEngine POST form bodies (entsyncengine.dll @ 0x180281f10, 0x180372fc0)
    let wmi = WorkspaceGetMetaInfo {
        app_id: AppId::Personal,
        fidlist: vec![WorkspaceMetaInfoItem {
            fsid: 100_200_300,
            version: 1,
        }],
    };
    let w_wmi = wmi
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_wmi.method, Method::POST);
    let (_, wmi_body) = w_wmi.body_bytes().unwrap();
    let wmi_str = String::from_utf8(wmi_body).unwrap();
    assert!(wmi_str.contains("fidlist="));
    assert!(wmi_str.contains("type=batch"));

    let sset = EntWorkspaceSyncSet {
        device_name: "DESKTOP-PC".into(),
        device_addr: "001122334455".into(),
        paths: vec![RemotePath::new("/My Docs").unwrap()],
        sync_status: "1".into(),
        uk: 1_234_567_890,
        behavior: None,
    };
    let w_sset = sset
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    let (_, sset_body) = w_sset.body_bytes().unwrap();
    let sset_str = String::from_utf8(sset_body).unwrap();
    assert!(sset_str.contains("paths="));
    assert!(sset_str.contains("sync_status=1"));
}

#[test]
fn test_im_and_activities_wire_requests() {
    use bdnd_core::api::activities::{ActConf, NoticeNewNum};
    use bdnd_core::api::im::{BaseMboxBatchStreaming, MboxMsgShareInfo, MboxMsgStreaming};

    let (cfg, session) = fixture_config_and_session();

    let share_direct = MboxMsgShareInfo {
        from_uk: 1001,
        to_uk: Some(2002),
        gid: None,
        fs_id: 99999,
        msg_id: "msg_1".into(),
        timestamp: 1_700_000_000,
        sign: "deadbeef".into(),
        bdstoken: "tok123".into(),
    };
    let w_dir = share_direct
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_dir.method, Method::GET);
    assert!(
        w_dir
            .url
            .starts_with("https://pan.baidu.com/mbox/msg/shareinfo?")
    );
    assert!(w_dir.url.contains("app_id=250528"));
    assert!(w_dir.url.contains("from_uk=1001&to_uk=2002&type=1"));
    assert!(
        w_dir.url.contains(
            "fs_id=99999&msg_id=msg_1&timestamp=1700000000&sign=deadbeef&bdstoken=tok123"
        )
    );

    let stream_group = MboxMsgStreaming {
        stream_type: "M3U8_AUTO_720".into(),
        from_uk: 1001,
        to_uk: None,
        gid: Some(555),
        fs_id: 99999,
        msg_id: "msg_2".into(),
        timestamp: 1_700_000_000,
        sign: "cafebabe".into(),
        bdstoken: "tok123".into(),
    };
    let w_str = stream_group
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_str.method, Method::GET);
    assert!(
        w_str
            .url
            .starts_with("https://pan.baidu.com/mbox/msg/streaming?")
    );
    assert!(
        w_str
            .url
            .contains("stream_type=M3U8_AUTO_720&ehps=0&esl=1&from_uk=1001&gid=555&type=2")
    );

    let batch = BaseMboxBatchStreaming {
        timestamp: 1_700_000_000,
        sign: "batchsig".into(),
    };
    let w_batch = batch
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_batch
            .url
            .starts_with("https://pan.baidu.com/basembox/batch/streaming?")
    );
    assert!(w_batch.url.contains("timestamp=1700000000&sign=batchsig"));

    let act = ActConf {
        conf_key: Some("pc_buy".into()),
        method: Some("get".into()),
        channel: None,
    };
    let w_act = act
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(w_act.url.starts_with("https://pan.baidu.com/act/api/conf?"));
    assert!(w_act.url.contains("conf_key=pc_buy&method=get"));

    let notice = NoticeNewNum {};
    let w_notice = notice
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_notice
            .url
            .starts_with("https://pan.baidu.com/notice/newnum?")
    );
}

#[test]
fn test_bnusdk_batch_upload_wire_requests() {
    use bdnd_core::api::upload::{
        BatchCreateCommit, BatchGetFileList, BatchPrecreate, Superfile2BatchUpload,
    };

    let (cfg, session) = fixture_config_and_session();
    let param = r#"{"file_info":[]}"#.to_owned();

    let bp = BatchPrecreate {
        param: param.clone(),
    };
    let w_bp = bp
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_bp.method, Method::POST);
    assert!(
        w_bp.url
            .starts_with("https://pan.baidu.com/api/batchprecreate?")
    );
    let (ct, body) = w_bp.body_bytes().unwrap();
    assert_eq!(ct, "application/x-www-form-urlencoded");
    assert!(String::from_utf8(body).unwrap().contains("param=%7B"));

    let bgl = BatchGetFileList {
        param: param.clone(),
    };
    let w_bgl = bgl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_bgl.method, Method::POST);
    assert!(
        w_bgl
            .url
            .starts_with("https://pan.baidu.com/api/batch/getfilelist?")
    );

    let sf2 = Superfile2BatchUpload {
        uploadid: "up_123".into(),
        partseq: 2,
        enterprise: true,
        wp_retry_num: Some(1),
        chunk: vec![1, 2, 3, 4],
    };
    let w_sf2 = sf2
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_sf2.method, Method::POST);
    assert!(
        w_sf2
            .url
            .starts_with("https://d.pcs.baidu.com/rest/2.0/pcs/superfile2?")
    );
    assert!(w_sf2.url.contains(
        "method=batchupload&uploadid=up_123&partseq=2&product_type=enterprise&wp_retry_num=1"
    ));
    let (sf2_ct, sf2_body) = w_sf2.body_bytes().unwrap();
    assert!(
        sf2_ct.starts_with("multipart/form-data; boundary="),
        "ct={sf2_ct}"
    );
    assert!(
        String::from_utf8_lossy(&sf2_body)
            .contains("Content-Disposition: form-data; name=\"filename\"; filename=\"name\"")
    );

    let bc = BatchCreateCommit { param };
    let w_bc = bc
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_bc.method, Method::POST);
    assert!(
        w_bc.url
            .starts_with("https://pan.baidu.com/api/batchcreate?a=commit")
    );
}

#[test]
fn test_ai_image_edit_sdk_wire_requests() {
    use bdnd_core::api::ai::{AigcCreate, Img2DocPic2Json, Img2DocWordCreate};

    let (cfg, session) = fixture_config_and_session();

    let aigc = AigcCreate {
        cuid: "test_cuid".into(),
        payload: serde_json::json!({ "scene": "cutout" }),
    };
    let w_aigc = aigc
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_aigc.method, Method::POST);
    assert!(
        w_aigc
            .url
            .starts_with("https://pan.baidu.com/yike/aihub/aigc/create?")
    );
    assert!(w_aigc.url.contains("app_id=250528&cuid=test_cuid"));
    let (ct, body) = w_aigc.body_bytes().unwrap();
    assert_eq!(ct, "application/json");
    assert!(String::from_utf8(body).unwrap().contains("cutout"));

    let p2j = Img2DocPic2Json {
        cuid: "".into(),
        payload: serde_json::json!({ "img": "abc" }),
    };
    let w_p2j = p2j
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_p2j
            .url
            .starts_with("https://pan.baidu.com/api/img2doc/pic2json?")
    );

    let wc = Img2DocWordCreate {
        cuid: "".into(),
        payload: serde_json::json!({ "pages": 1 }),
    };
    let w_wc = wc
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_wc.url
            .starts_with("https://pan.baidu.com/api/img2doc/wordcreate?")
    );
}

#[test]
fn test_sync_entsyncengine_and_backup_quota_wire_requests() {
    use bdnd_core::api::sync::{
        BackupQuotaCheck, EntWorkspaceDiffRevision, EntWorkspaceHeadRevision,
    };

    let (cfg, session) = fixture_config_and_session();

    let bq = BackupQuotaCheck {};
    let w_bq = bq
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_bq.method, Method::GET);
    assert!(
        w_bq.url
            .starts_with("https://pan.baidu.com/api/backupquota/check?")
    );

    let diff = EntWorkspaceDiffRevision {
        r1: "10".into(),
        r2: "20".into(),
        path: RemotePath::new("/_pcs_.workspace").unwrap(),
        start: 0,
        limit: 100,
        ignore_del_v2: 1,
    };
    let w_diff = diff
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_diff.method, Method::POST);
    assert!(w_diff.url.starts_with(
        "https://pan.baidu.com/ent/workspace/revision/diffrevision?product_type=workspace"
    ));
    let (_, diff_body) = w_diff.body_bytes().unwrap();
    let diff_str = String::from_utf8(diff_body).unwrap();
    assert!(diff_str.contains("r2=20&r1=10"));
    assert!(diff_str.contains("start=0&limit=100&ignore_del_v2=1"));

    let head = EntWorkspaceHeadRevision {};
    let w_head = head
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_head.method, Method::GET);
    assert!(w_head.url.starts_with(
        "https://pan.baidu.com/ent/workspace/revision/headrevision?product_type=workspace"
    ));
}

#[test]
fn test_auth_logonbd_and_download_enterprise_wire_requests() {
    use bdnd_core::api::auth::{DeviceAntiCheck, SecurityGetCountryCode, WindowsSdkCheckUpdate};
    use bdnd_core::api::download::{CheckAplDownload, EnterprisePcsFileDownload, ShareDownload};
    use bdnd_core::api::enterprise::EnterpriseFileMetas;

    let (cfg, session) = fixture_config_and_session();

    let anti = DeviceAntiCheck {};
    let w_anti = anti
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_anti
            .url
            .starts_with("https://pan.baidu.com/api/device/anticheck?")
    );

    let upd = WindowsSdkCheckUpdate {
        guid: "00112233".into(),
        tpl: "netdisk".into(),
        version: "1.2.3".into(),
        sysinfo: Some("win11".into()),
    };
    let w_upd = upd
        .build_wire_request(&cfg, None, 1_700_000_000, 0)
        .unwrap();
    assert!(
        w_upd
            .url
            .starts_with("https://passport.baidu.com/v3/security/api/windowssdkcheckupdate?")
    );
    assert!(
        w_upd
            .url
            .contains("guid=00112233&tpl=netdisk&version=1.2.3&sysinfo=win11")
    );

    let cc = SecurityGetCountryCode {
        appid: 1,
        sdkversion: "1.0.0".into(),
    };
    let w_cc = cc.build_wire_request(&cfg, None, 1_700_000_000, 0).unwrap();
    assert_eq!(
        w_cc.url,
        "https://passport.baidu.com/v3/security/securitygetcountrycode?needcn=1&appid=1&sdkversion=1.0.0"
    );

    let apl = CheckAplDownload {
        path: Some(RemotePath::new("/test.bin").unwrap()),
    };
    let w_apl = apl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_apl
            .url
            .starts_with("https://pan.baidu.com/api/checkapl/download?path=%2Ftest.bin")
    );

    let sdl = ShareDownload {
        start: Some(0),
        limit: Some(50),
        timestamp: 1_700_000_000,
        sign: "sharesig".into(),
    };
    let w_sdl = sdl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_sdl.method, Method::POST);
    assert!(
        w_sdl
            .url
            .starts_with("https://pan.baidu.com/api/sharedownload?start=0&limit=50&timestamp=1700000000&sign=sharesig")
    );

    let edl = EnterprisePcsFileDownload {
        path: RemotePath::new("/org/doc.pdf").unwrap(),
        cid: "org_1".into(),
        open_pflag: 0,
    };
    let w_edl = edl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_edl
            .url
            .starts_with("https://pan.baidu.com/mid_enterprise_v2/rest/2.0/pcs/file?")
    );
    assert!(
        w_edl
            .url
            .contains("app_id=24029990&method=download&check_blue=1&ec=1&path=%2Forg%2Fdoc.pdf&cid=org_1&open_pflag=0")
    );

    let emetas = EnterpriseFileMetas {
        cid: "org_1".into(),
        fsids: vec![111, 222],
    };
    let w_emetas = emetas
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_emetas
            .url
            .starts_with("https://pan.baidu.com/mid_enterprise_v2/api/filemetas?")
    );
    assert!(w_emetas.url.contains("app_id=24029990&cid=org_1&fsids="));
}

#[test]
fn test_config_minosagent_and_kernel_wire_requests() {
    use bdnd_core::api::config::{
        JomoceWangpanReport, MinosNetdiskLogSet, MinosNetdiskTimestampGet, P2pQueryPop,
    };

    let (cfg, session) = fixture_config_and_session();

    let log = MinosNetdiskLogSet {
        payload: b"xlog-batch".to_vec(),
    };
    let w_log = log
        .build_wire_request(&cfg, None, 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_log.method, Method::POST);
    assert_eq!(
        w_log.url,
        "https://diskapi.baidu.com/rest/2.0/netdisk/log?method=set"
    );
    let (ct, body) = w_log.body_bytes().unwrap();
    assert_eq!(ct, "application/octet-stream");
    assert_eq!(body, b"xlog-batch");

    let ts = MinosNetdiskTimestampGet {};
    let w_ts = ts.build_wire_request(&cfg, None, 1_700_000_000, 0).unwrap();
    assert_eq!(w_ts.method, Method::GET);
    assert_eq!(
        w_ts.url,
        "https://diskapi.baidu.com/rest/2.0/netdisk/timestamp?method=get"
    );

    let pop = P2pQueryPop {};
    let w_pop = pop
        .build_wire_request(&cfg, None, 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_pop.method, Method::GET);
    assert_eq!(w_pop.url, "http://nj.t.bcsp2p.baidu.com:8827/pop/query_pop");

    let rep = JomoceWangpanReport {
        payload: b"report-data".to_vec(),
    };
    let w_rep = rep
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_rep.method, Method::POST);
    assert_eq!(w_rep.url, "http://report.jomoce.baidu.com/wangpan/report");
    let (rep_ct, rep_body) = w_rep.body_bytes().unwrap();
    assert_eq!(rep_ct, "application/octet-stream");
    assert_eq!(rep_body, b"report-data");
}

#[test]
fn test_wave1_to_3_native_and_external_wire_requests() {
    use bdnd_core::api::auth::{PassportCheckUsername, WappassWinsdkConfig};
    use bdnd_core::api::config::{
        CmsConfigQuery, NsclickBeacon, P2pAlltQueryPop, PopBlockError, SentryClientMinidump,
        SpeechOfflineTobRegister,
    };
    use bdnd_core::api::download::{PcsAdv, PcsBatchDownload};
    use bdnd_core::api::dss::{ChannelAuth, ChannelToken, InvokerCheck};
    use bdnd_core::api::knowledge::{WikiDocsCreate, WikiDocsCreateResponse};
    use bdnd_core::api::media::StarBatchStreaming;
    use bdnd_core::api::share::ShareBatchStreaming;
    use std::collections::BTreeMap;

    let (cfg, session) = fixture_config_and_session();

    // logonbd.dll SAPI signed POST
    let chk = PassportCheckUsername {
        appid: 1,
        tpl: "netdisk".into(),
        username: "demo_user".into(),
        bduss: "EXAMPLE_BDUSS_VALUE".into(),
        ptoken: "EXAMPLE_PTOKEN".into(),
        sign_key: "EXAMPLE_SAPI_KEY".into(),
    };
    let w_chk = chk
        .build_wire_request(&cfg, None, 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_chk.method, Method::POST);
    assert_eq!(
        w_chk.url,
        "https://passport.baidu.com/v3/ucenter/checkusername"
    );
    let (_, chk_body) = w_chk.body_bytes().unwrap();
    assert!(String::from_utf8(chk_body).unwrap().contains("&sig="));

    // wappass external config never leaks cookies/rand
    let wp = WappassWinsdkConfig;
    let w_wp = wp
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap();
    assert_eq!(
        w_wp.url,
        "https://wappass.baidu.com/static/appsapi/conf/winsdk.txt"
    );
    assert!(!w_wp.headers.iter().any(|(k, _)| k == "Cookie"));
    assert!(!w_wp.url.contains("rand="));

    // channelpcsdk.dll external push channel
    let ch = ChannelToken {
        timestamp: 1_700_000_000,
        auth: ChannelAuth::Bduss("EXAMPLE_BDUSS_VALUE".into()),
        appid: "1981342".into(),
        device_id: "dev_1".into(),
        device_name: "pc".into(),
        info: None,
    };
    let w_ch = ch
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_ch.method, Method::POST);
    assert!(
        w_ch.url
            .starts_with("https://channel.api.duapp.com/rest/2.0/channel/channel?method=token&")
    );
    assert!(w_ch.url.contains("expires=1700036000&v=1&"));
    assert!(!w_ch.headers.iter().any(|(k, _)| k == "Cookie"));

    // Browser invoker check
    let inv = InvokerCheck {
        browser_id: "br_1".into(),
        seq: "42".into(),
    };
    let w_inv = inv
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_inv
            .url
            .starts_with("https://pan.baidu.com/api/invoker/check?browserId=br_1&seq=42&")
    );

    // PCS batchdownload & pcs/adv
    let bdl = PcsBatchDownload {
        app_id: AppId::Personal,
        zipcontent: r#"{"fsid_list":[1,2]}"#.into(),
        zipname: "archive.zip".into(),
    };
    let w_bdl = bdl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_bdl.method, Method::POST);
    assert!(
        w_bdl.url.starts_with(
            "https://pcs.baidu.com/rest/2.0/pcs/file?method=batchdownload&app_id=250528"
        )
    );
    assert!(w_bdl.url.contains("&rand="));

    let adv = PcsAdv {
        m: "left".into(),
        ot: 3,
        sid: "10045".into(),
        pid: "pid_1".into(),
        uk: 1_234_567_890,
        s: bdnd_core::crypto::compute_pcs_adv_sign("sk_1", 1_700_000_000_000, "pid_1"),
        sk: "sk_1".into(),
    };
    let w_adv = adv
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_adv
            .url
            .starts_with("https://pan.baidu.com/rest/2.0/pcs/adv?m=left&ot=3&sid=10045&pid=pid_1&")
    );

    // kernel.dll CMS, POP, P2P, SpeechSDK, Sentry, nsclick
    let cms = CmsConfigQuery::default();
    let w_cms = cms
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_cms
            .url
            .starts_with("https://pan.baidu.com/cms/config?method=query&")
    );

    let pop_err = PopBlockError {
        origin: "http://1.2.3.4:8827".into(),
        fgid: "fg1".into(),
        blockid: "b1".into(),
        uk: 42,
    };
    let w_pe = pop_err
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap();
    assert_eq!(
        w_pe.url,
        "http://1.2.3.4:8827/pop/blockerror?fgid=fg1&blockid=b1&uk=42"
    );
    assert!(!w_pe.headers.iter().any(|(k, _)| k == "Cookie"));

    for w in [
        P2pAlltQueryPop::default()
            .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
            .unwrap(),
        SpeechOfflineTobRegister {
            payload: b"reg-payload".to_vec(),
        }
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap(),
        SentryClientMinidump {
            sentry_key: "k".into(),
            payload: vec![1, 2],
        }
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap(),
        NsclickBeacon {
            params: BTreeMap::from([("pid".into(), "1".into())]),
        }
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap(),
    ] {
        assert!(!w.headers.iter().any(|(k, _)| k == "Cookie"));
        assert!(!w.url.contains("rand2="));
    }

    // Wiki JSON body + custom x-wiki-access header
    let wd = WikiDocsCreate {
        cid: "org_1".into(),
        front_trace_id: "tr_1".into(),
        x_wiki_access: "wiki_tok".into(),
        position: 0,
        parent_guid: "pg_1".into(),
        name: "Notes".into(),
        space_guid: "sg_1".into(),
        book_type: 1,
        group_guid: "gg_1".into(),
        repository_guid: "rg_1".into(),
    };
    let w_wd = wd
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_wd.method, Method::POST);
    assert!(
        w_wd.headers
            .iter()
            .any(|(k, v)| k == "x-wiki-access" && v == "wiki_tok")
    );
    assert!(
        w_wd.headers
            .iter()
            .any(|(k, v)| k == "Content-Type" && v == "application/json")
    );
    let _: fn(WikiDocsCreateResponse) = |_| {};

    // kernel.dll share/star batch streaming
    let sbs = ShareBatchStreaming {
        stream_type: bdnd_core::api::media::MediaStreamProfile::M3u8Auto720.to_string(),
        fsids: vec![100, 200],
        shareid: 99,
        pwd: Some("abcd".into()),
        sekey: None,
        uk: 1_234_567_890,
    };
    let w_sbs = sbs
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_sbs.method, Method::POST);
    assert!(
        w_sbs
            .url
            .starts_with("https://pan.baidu.com/share/batch/streaming?")
    );
    assert!(w_sbs.url.contains("check_blue=1"));
    assert!(w_sbs.url.contains("type=M3U8_AUTO_720"));
    assert!(w_sbs.url.contains("&psign="));
    let (_, sbs_body) = w_sbs.body_bytes().unwrap();
    assert!(
        String::from_utf8(sbs_body)
            .unwrap()
            .contains("shareid=99&pwd=abcd&uk=1234567890")
    );

    let stbs = StarBatchStreaming {
        stream_type: bdnd_core::api::media::MediaStreamProfile::M3u8Auto720,
        dk: 7,
        uk: 1_234_567_890,
        fs_ids: vec![100, 200],
    };
    let w_stbs = stbs
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 0)
        .unwrap();
    assert_eq!(w_stbs.method, Method::GET);
    assert!(w_stbs.url.starts_with(
        "https://pan.baidu.com/star/batch/streaming?type=M3U8_AUTO_720&dk=7&uk=1234567890"
    ));
}

#[test]
fn test_wave1_to_3_asar_endpoint_families_wire_requests() {
    use bdnd_core::api::activities::{
        RewardCenterFilterList, RewardCenterParticipate, TaskScoreSave,
    };
    use bdnd_core::api::ai::AiSearchQuerySug;
    use bdnd_core::api::enterprise::ApaasFilePrecreate;
    use bdnd_core::api::im::{BaseMboxConsoleRuleList, ImboxMsgPull};
    use bdnd_core::api::ostp::OstpCommentAdd;

    let (cfg, session) = fixture_config_and_session();

    let rc = RewardCenterParticipate {
        task_id: "1".into(),
    };
    let w_rc = rc
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_rc.headers
            .iter()
            .any(|(k, v)| k == "Content-Type" && v == "application/json")
    );
    assert_eq!(w_rc.body_bytes().unwrap().1, br#"{"task_id":"1"}"#);

    let rfl = RewardCenterFilterList::default();
    let w_rfl = rfl
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_rfl
            .url
            .starts_with("https://pan.baidu.com/reward/center/filterlist?version=8.9.5&")
    );

    let ts = TaskScoreSave {
        uk: 1_234_567_890,
        task_id: "task_1".into(),
        time: 1_700_000_000,
        task_from: "pc".into(),
        token: bdnd_core::crypto::compute_taskscore_token(
            "task_1",
            1_234_567_890,
            "rnd",
            1_700_000_000,
        ),
    };
    let w_ts = ts
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_ts.method, Method::POST);
    assert_eq!(
        w_ts.body_bytes().unwrap().0,
        "application/x-www-form-urlencoded"
    );

    let bm = BaseMboxConsoleRuleList {
        entity_type: 1,
        entity_id: 1,
    };
    let w_bm = bm
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_bm.url
            .starts_with("https://pan.baidu.com/basembox/console/rulelist")
    );

    let im = ImboxMsgPull {
        pulltype: 0,
        sids: vec![],
        needprofile: 1,
        identity: 0,
        showtransfer: Some(1),
    };
    let w_im = im
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(w_im.url.starts_with("https://pan.baidu.com/imbox/msg/pull"));

    let sug = AiSearchQuerySug {
        cuid: "test_cuid".into(),
        req_num: 30,
    };
    let w_sug = sug
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert_eq!(w_sug.body_bytes().unwrap().0, "application/json");

    let ap = ApaasFilePrecreate {
        path: RemotePath::new("/org/file.bin").unwrap(),
        target_path: "/org".into(),
        block_list: vec![HexMd5Lower::new("d41d8cd98f00b204e9800998ecf8427e").unwrap()],
        uploadid: None,
        local_ctime: None,
        local_mtime: None,
        ext_params: std::collections::BTreeMap::new(),
    };
    let w_ap = ap
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_ap.url
            .starts_with("https://pan.baidu.com/apaas/1.0/file/precreate")
    );

    let oc = OstpCommentAdd {
        shared_space_id: "sp_1".into(),
        fsid: 100200300,
        content: "hello".into(),
        parent_id: String::new(),
        reply_to_uk: 0,
        index_info: None,
        extra_fields: std::collections::BTreeMap::new(),
    };
    let w_oc = oc
        .build_wire_request(&cfg, Some(&session), 1_700_000_000, 123_456)
        .unwrap();
    assert!(
        w_oc.url
            .starts_with("https://pan.baidu.com/api/ostp/file/comment/add")
    );
    assert_eq!(w_oc.body_bytes().unwrap().0, "application/json");
}

#[test]
fn test_report_device_feedback_prepare_at_and_extra_headers() {
    use bdnd_core::BdndClient;
    use bdnd_core::api::ai::AiTransFeedbackAdd;
    use bdnd_core::api::config::ConfigReportDevice;
    use bdnd_core::api::knowledge::WikiDocsDir;
    use bdnd_core::types::ClientType;

    let (cfg, session) = fixture_config_and_session();
    let channel = cfg.channel();
    let devuid = cfg.devuid.to_string();

    let mut client = BdndClient::new(cfg).unwrap();
    client.set_session(session);

    let w_dev = client
        .prepare_at(
            &ConfigReportDevice {
                clienttype: ClientType::Windows,
                channel,
                device_id: devuid,
                timestamp: 1_700_000_000,
            },
            1_700_000_000,
            123_456,
        )
        .unwrap();
    assert_eq!(w_dev.method, Method::POST);
    assert!(
        w_dev
            .url
            .starts_with("https://pan.baidu.com/api/report/device?")
    );
    let (ct, body) = w_dev.body_bytes().unwrap();
    assert_eq!(ct, "application/x-www-form-urlencoded");
    let body_str = String::from_utf8(body).unwrap();
    assert!(body_str.contains("sign=4e2c95073adcbf2c21ac759865c32644af96a2eb"));
    assert!(body_str.contains("timestamp=1700000000"));

    let w_fb = client
        .prepare_at(
            &AiTransFeedbackAdd {
                fsid: 100_200_300,
                share_uk: 1_234_567_890,
                group_id: 0,
                msg_id: 0,
                msg_uk: 0,
                model_type: 4,
                op_type: 1,
                feedback_type: "1,2".into(),
                feedback_content: r#"{"content":"timing off","timestamp":42}"#.into(),
            },
            1_700_000_000,
            123_456,
        )
        .unwrap();
    let (fb_ct, fb_body) = w_fb.body_bytes().unwrap();
    assert_eq!(fb_ct, "application/json");
    let fb_json: serde_json::Value = serde_json::from_slice(&fb_body).unwrap();
    assert_eq!(fb_json["fsid"], 100_200_300);
    assert_eq!(fb_json["model_type"], 4);
    assert_eq!(fb_json["op_type"], 1);
    assert_eq!(fb_json["feedback_type"], "1,2");

    let w_wiki = client
        .prepare_at(
            &WikiDocsDir {
                cid: "0".into(),
                front_trace_id: "trace_1".into(),
                parent_guid: "p1".into(),
                repository_guid: "r1".into(),
                x_wiki_access: "wiki_token_abc".into(),
            },
            1_700_000_000,
            123_456,
        )
        .unwrap();
    assert!(
        w_wiki
            .headers
            .iter()
            .any(|(k, v)| k == "x-wiki-access" && v == "wiki_token_abc")
    );
}

#[test]
fn test_bduss_login_response_nested_string_and_legacy_shapes() {
    use bdnd_core::api::auth::{BdussLoginResponse, PassportAuthResponse};

    // 1. Real nested `res` JSON object with errno 110000 and numeric uid
    let nested: BdussLoginResponse = serde_json::from_value(serde_json::json!({
        "errno": 110000,
        "errmsg": "",
        "res": {
            "bduss": "REAL_BDUSS",
            "ptoken": "REAL_PTOKEN",
            "stoken": "PASS_STOKEN_VAL",
            "stoken_list": { "netdisk": "NETDISK_STOKEN_VAL" },
            "uid": 12345u64,
            "uname": "alice"
        }
    }))
    .unwrap();
    assert!(nested.is_ok());
    assert_eq!(nested.effective_bduss().as_deref(), Some("REAL_BDUSS"));
    assert_eq!(nested.effective_ptoken().as_deref(), Some("REAL_PTOKEN"));
    assert_eq!(
        nested.effective_stoken_for("netdisk").as_deref(),
        Some("NETDISK_STOKEN_VAL")
    );
    assert_eq!(
        nested.effective_pass_stoken().as_deref(),
        Some("PASS_STOKEN_VAL")
    );
    assert_eq!(nested.effective_uid().as_deref(), Some("12345"));
    assert_eq!(nested.effective_username().as_deref(), Some("alice"));
    let creds = nested.to_passport_credentials();
    assert_eq!(creds.bduss, "REAL_BDUSS");
    assert_eq!(creds.ptoken, "REAL_PTOKEN");
    assert_eq!(creds.pass_stoken, "PASS_STOKEN_VAL");
    assert_eq!(creds.uid, "12345");
    assert_eq!(creds.username, "alice");

    // 2. Stringified `errno`, JSON-stringified `res`, and JSON-stringified `stoken_list`
    let stringified: BdussLoginResponse = serde_json::from_value(serde_json::json!({
        "errno": "0",
        "res": r#"{"bduss":"STR_BDUSS","ptoken":"STR_PTOKEN","stoken_list":"{\"netdisk\":\"STR_NETDISK_STOKEN\"}","uid":"67890","displayname":"Alice Display"}"#
    }))
    .unwrap();
    assert!(stringified.is_ok());
    assert_eq!(stringified.effective_bduss().as_deref(), Some("STR_BDUSS"));
    assert_eq!(
        stringified.effective_ptoken().as_deref(),
        Some("STR_PTOKEN")
    );
    assert_eq!(
        stringified.effective_stoken_for("netdisk").as_deref(),
        Some("STR_NETDISK_STOKEN")
    );
    assert_eq!(stringified.effective_uid().as_deref(), Some("67890"));
    assert_eq!(
        stringified.effective_username().as_deref(),
        Some("Alice Display")
    );

    // 3. Legacy top-level fallback
    let legacy: BdussLoginResponse = serde_json::from_value(serde_json::json!({
        "errno": 0,
        "bduss": "LEG_BDUSS",
        "ptoken": "LEG_PTOKEN",
        "stoken": "LEG_PASS_STOKEN",
        "stoken_list": { "netdisk": "LEG_NETDISK_STOKEN" },
        "uid": "999",
        "username": "legacy_user"
    }))
    .unwrap();
    assert!(legacy.is_ok());
    assert_eq!(legacy.effective_bduss().as_deref(), Some("LEG_BDUSS"));
    assert_eq!(legacy.effective_ptoken().as_deref(), Some("LEG_PTOKEN"));
    assert_eq!(
        legacy.effective_stoken_for("netdisk").as_deref(),
        Some("LEG_NETDISK_STOKEN")
    );
    assert_eq!(
        legacy.effective_pass_stoken().as_deref(),
        Some("LEG_PASS_STOKEN")
    );
    assert_eq!(legacy.effective_uid().as_deref(), Some("999"));
    assert_eq!(legacy.effective_username().as_deref(), Some("legacy_user"));

    // 4. PassportAuthResponse stringified errno, errmsg, and single-product stoken fallback
    let err_resp: PassportAuthResponse = serde_json::from_value(serde_json::json!({
        "errno": "2",
        "errmsg": "Auth Login Params Not Corret"
    }))
    .unwrap();
    assert_eq!(err_resp.errno, 2);
    assert_eq!(err_resp.error_message(), "Auth Login Params Not Corret");
    assert_eq!(err_resp.stoken_for("netdisk"), None);

    let single_stoken: PassportAuthResponse = serde_json::from_value(serde_json::json!({
        "errno": 0,
        "stoken": "FALLBACK_STOKEN"
    }))
    .unwrap();
    assert_eq!(single_stoken.errno, 0);
    assert_eq!(single_stoken.stoken_for("netdisk"), Some("FALLBACK_STOKEN"));
}

#[test]
fn test_pan_bootstrap_attaches_unsigned_desktop_common_params() {
    use bdnd_core::api::auth::{
        AccountUinfo, LoginStatus, LoginStatusResponse, ReportUser, ReportUserAction, WechatQrCode,
    };
    use bdnd_core::api::tickets::MembershipUserQueryResponse;
    use bdnd_core::types::VipType;

    let (cfg, _session) = fixture_config_and_session();

    for (name, wire) in [
        (
            "LoginStatus",
            LoginStatus
                .build_wire_request(&cfg, None, 1_700_000_000, 123_456)
                .unwrap(),
        ),
        (
            "AccountUinfo",
            AccountUinfo
                .build_wire_request(&cfg, None, 1_700_000_000, 123_456)
                .unwrap(),
        ),
        (
            "ReportUser",
            ReportUser {
                action: ReportUserAction::PcDesktopLogin,
            }
            .build_wire_request(&cfg, None, 1_700_000_000, 123_456)
            .unwrap(),
        ),
    ] {
        assert!(wire.url.contains("clienttype=8"), "{name}: {}", wire.url);
        assert!(
            wire.url
                .contains("channel=Windows_10.0.22631_Uniyunguanjia_netdisk_"),
            "{name}: {}",
            wire.url
        );
        assert!(
            wire.url.contains("version=8.11.2.101"),
            "{name}: {}",
            wire.url
        );
        assert!(
            wire.url.contains("devuid=BDIMXV2-O_"),
            "{name}: {}",
            wire.url
        );
        assert!(wire.url.contains("win64=1"), "{name}: {}", wire.url);
        assert!(wire.url.contains("vip=0"), "{name}: {}", wire.url);
        assert!(wire.url.contains("vip_level=0"), "{name}: {}", wire.url);
        assert!(
            wire.url.contains("logid=MTcwMDAwMDAwMCwxMjM0NTY%3D"),
            "{name}: {}",
            wire.url
        );
        assert!(!wire.url.contains("&rand="), "{name}: {}", wire.url);
        assert!(!wire.url.contains("&rand2="), "{name}: {}", wire.url);
    }

    let report_wire = ReportUser {
        action: ReportUserAction::PcDesktopLogin,
    }
    .build_wire_request(&cfg, None, 1_700_000_000, 123_456)
    .unwrap();
    let (_, report_body) = report_wire.body_bytes().unwrap();
    let report_str = String::from_utf8(report_body).unwrap();
    assert!(report_str.contains("action=pc_uniyunguanjia_login"));
    assert!(report_str.contains("need_boardinfo=1"));

    // Explicit `clienttype` on PanBootstrap endpoints must not be duplicated.
    let wx = WechatQrCode {
        width: 150,
        clienttype: 21,
        shorturl: "https://pan.baidu.com/s/1abc".into(),
        pwd: None,
    }
    .build_wire_request(&cfg, None, 1_700_000_000, 123_456)
    .unwrap();
    assert_eq!(wx.url.matches("clienttype=").count(), 1, "{}", wx.url);
    assert!(wx.url.contains("clienttype=21"), "{}", wx.url);

    // LoginStatusResponse loose types & show_msg error helper
    let ls_ok: LoginStatusResponse = serde_json::from_value(serde_json::json!({
        "errno": 0,
        "login_info": {
            "uk": "1234567890",
            "username": null,
            "bdstoken": "BDS_OK"
        }
    }))
    .unwrap();
    let info = ls_ok.login_info.unwrap();
    assert_eq!(info.uk, 1_234_567_890);
    assert_eq!(info.username, "");
    assert_eq!(info.bdstoken, "BDS_OK");

    let ls_err: LoginStatusResponse = serde_json::from_value(serde_json::json!({
        "errno": 2,
        "show_msg": "参数错误"
    }))
    .unwrap();
    assert_eq!(ls_err.error_message(), "参数错误");

    // MembershipUserQueryResponse loose types, null product_infos, and cluster/detail_cluster resolution
    let mem_null: MembershipUserQueryResponse = serde_json::from_value(serde_json::json!({
        "error_code": 0,
        "currenttime": "1700000000",
        "product_infos": null,
        "level_info": { "current_level": "3" }
    }))
    .unwrap();
    assert_eq!(mem_null.resolve_vip_tier(), (VipType::Normal, 3));

    let mem_svip: MembershipUserQueryResponse = serde_json::from_value(serde_json::json!({
        "error_code": 0,
        "currenttime": 1000,
        "product_infos": [
            {
                "product_name": "vip0",
                "product_id": 12345,
                "cluster": "vip",
                "detail_cluster": "vip",
                "start_time": 500,
                "end_time": 2000
            },
            {
                "product_name": "svip2_nd",
                "product_id": 67890,
                "cluster": "vip",
                "detail_cluster": "svip",
                "start_time": 500,
                "end_time": 2000
            }
        ],
        "level_info": { "current_level": 8 }
    }))
    .unwrap();
    assert_eq!(mem_svip.resolve_vip_tier(), (VipType::Svip, 8));

    let mem_legacy: MembershipUserQueryResponse = serde_json::from_value(serde_json::json!({
        "error_code": 0,
        "currenttime": 1000,
        "product_infos": [
            {
                "product_name": "vip2_nd",
                "status": "0",
                "end_time": "2000"
            }
        ],
        "level_info": { "current_level": 2 }
    }))
    .unwrap();
    assert_eq!(mem_legacy.resolve_vip_tier(), (VipType::Vip, 2));
}
