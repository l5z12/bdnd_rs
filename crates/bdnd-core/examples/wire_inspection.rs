//! Offline wire-request inspection and transit decryption round-trip example.
//!
//! Run with: `cargo run -p bdnd-core --example wire_inspection`

use bdnd_core::api::auth::PassportAuth;
use bdnd_core::api::config::ConfigReportDevice;
use bdnd_core::api::download::LocateDownload;
use bdnd_core::api::dss::DssDeviceRegister;
use bdnd_core::api::fs::SearchFiles;
use bdnd_core::crypto::{DevUid, PcGuid};
use bdnd_core::transit::{EncryptKey, TransitDecryptor};
use bdnd_core::types::{ClientType, RemotePath, VipType};
use bdnd_core::{BdndClient, ClientConfig, NetdiskCookies, SessionState};

fn main() -> bdnd_core::Result<()> {
    let guid = PcGuid {
        cpu: "0".into(),
        disk: "0".into(),
        mac: "001122334455".into(),
        vol: "1A2B3C4D".into(),
    };
    let devuid = DevUid::generate("A1B2C3D4E5F6478990123456789ABCDE", &guid)?;
    let cfg = ClientConfig::windows_default(devuid.clone());
    let channel = cfg.channel();

    let mut client = BdndClient::new(cfg)?;
    client.set_session(SessionState::personal(
        NetdiskCookies {
            bduss: "EXAMPLE_BDUSS_VALUE".into(),
            stoken: "EXAMPLE_STOKEN_VALUE".into(),
        },
        1_234_567_890,
        "EXAMPLE_BDSTOKEN",
        "example_session_sign_key",
        VipType::Svip,
        5,
    ));

    let now = 1_700_000_000;
    let rand_u32 = 123_456;

    let requests = [
        (
            "SearchFiles",
            client.prepare_at(
                &SearchFiles {
                    keyword: "quarterly report".into(),
                    dir: Some(RemotePath::new("/My Docs")?),
                    recursion: true,
                    page: 1,
                    num: 50,
                    category: None,
                },
                now,
                rand_u32,
            )?,
        ),
        (
            "LocateDownload",
            client.prepare_at(
                &LocateDownload::personal(RemotePath::new("/video/clip.mp4")?, 1),
                now,
                rand_u32,
            )?,
        ),
        (
            "ConfigReportDevice",
            client.prepare_at(
                &ConfigReportDevice {
                    clienttype: ClientType::Windows,
                    channel,
                    device_id: devuid.to_string(),
                    timestamp: now,
                },
                now,
                rand_u32,
            )?,
        ),
        (
            "DssDeviceRegister",
            client.prepare_at(
                &DssDeviceRegister {
                    register_type: 0,
                    device_type: "pc".into(),
                    device_addr: "127.0.0.1".into(),
                },
                now,
                rand_u32,
            )?,
        ),
        (
            "PassportAuth",
            client.prepare_at(
                &PassportAuth {
                    bduss: "EXAMPLE_BDUSS_VALUE".into(),
                    ptoken: "EXAMPLE_PTOKEN".into(),
                    tpl_list: "netdisk".into(),
                },
                now,
                rand_u32,
            )?,
        ),
    ];

    for (label, wire) in requests {
        println!("=== {label} ===");
        println!("{} {}", wire.method, wire.url);
        for (k, v) in &wire.headers {
            println!("  {k}: {v}");
        }
        if let Some((ct, bytes)) = wire.body_bytes() {
            println!(
                "  Body ({ct}, {} bytes): {}",
                bytes.len(),
                String::from_utf8_lossy(&bytes)
            );
        }
        println!();
    }

    // Demonstrate AES-128-CTR transit slice decryption round-trip.
    let key = EncryptKey {
        key: "mykey".into(),
        algorithm_iv: "myiv".into(),
        algorithm_mode: "CTR".into(),
        algorithm_bit: 128,
        slice_size: None,
        padding: None,
        version: None,
    };
    let decryptor = TransitDecryptor::new(&key, 64)?;
    let original = b"Hello from Baidu Netdisk transit AES-128-CTR slice decryption!".to_vec();
    let mut buf = original.clone();
    decryptor.decrypt_in_place(0, &mut buf)?;
    assert_ne!(buf, original);
    decryptor.decrypt_in_place(0, &mut buf)?;
    assert_eq!(buf, original);
    println!("Transit AES-128-CTR round-trip OK ({} bytes).", buf.len());

    Ok(())
}
