//! Offline chunked upload planning example (`rapidupload` -> `precreate` -> `superfile2` ->
//! `create?a=commit`; `partcommit` is shown separately as resume-only for staged chunks).
//!
//! Run with: `cargo run -p bdnd-core --example upload_plan`

use bdnd_core::api::upload::{
    CreateCommit, PartCommit, PartCommitEntry, Precreate, RapidUpload, Superfile2Upload,
};
use bdnd_core::crypto::{
    DevUid, PcGuid, compute_part_crc32, compute_slice_md5, compute_upload_chunk_size, md5_hex_lower,
};
use bdnd_core::types::{AppId, RemotePath, UploadRtype, VipType};
use bdnd_core::{BdndClient, ClientConfig, NetdiskCookies, SessionState};

fn main() -> bdnd_core::Result<()> {
    let payload = vec![0x42u8; 300 * 1024]; // 300 KiB sample file
    let file_size = payload.len() as u64;
    let chunk_size = compute_upload_chunk_size(file_size);
    let content_md5 = md5_hex_lower(&payload);
    let slice_md5 = compute_slice_md5(&payload);
    let part_crc32 = compute_part_crc32(&payload);
    let block_list = vec![content_md5.clone()];
    let remote_path = RemotePath::new("/My Docs/sample.bin")?;

    println!("file_size  = {file_size} bytes");
    println!(
        "chunk_size = {chunk_size} bytes ({} MiB)",
        chunk_size / (1024 * 1024)
    );
    println!("content_md5 = {content_md5}");
    println!("slice_md5   = {slice_md5}");
    println!("part_crc32  = {part_crc32:#010x}");

    let devuid = DevUid::generate(
        "A1B2C3D4E5F6478990123456789ABCDE",
        &PcGuid {
            cpu: "0".into(),
            disk: "0".into(),
            mac: "001122334455".into(),
            vol: "1A2B3C4D".into(),
        },
    )?;
    let mut client = BdndClient::new(ClientConfig::windows_default(devuid))?;
    client.set_session(SessionState::personal(
        NetdiskCookies {
            bduss: "EXAMPLE_BDUSS_VALUE".into(),
            stoken: "EXAMPLE_STOKEN_VALUE".into(),
        },
        1_234_567_890,
        "EXAMPLE_BDSTOKEN",
        "example_session_sign_key",
        VipType::Normal,
        0,
    ));

    let now = 1_700_000_000;
    let rapid = client.prepare_at(
        &RapidUpload {
            path: remote_path.clone(),
            target_path: None,
            content_length: file_size,
            content_md5: content_md5.clone(),
            slice_md5: slice_md5.clone(),
            rtype: UploadRtype::Rename,
            block_list: Some(block_list.clone()),
            data_time: None,
            data_offset: None,
            data_length: None,
            data_content: None,
            local_ctime: Some(now),
            local_mtime: Some(now),
        },
        now,
        1,
    )?;
    let precreate = client.prepare_at(
        &Precreate {
            path: remote_path.clone(),
            target_path: None,
            size: file_size,
            isdir: false,
            block_list: block_list.clone(),
            rtype: UploadRtype::Rename,
            content_md5: Some(content_md5.clone()),
            slice_md5: Some(slice_md5),
            local_ctime: Some(now),
            local_mtime: Some(now),
        },
        now,
        2,
    )?;
    let superfile = client.prepare_at(
        &Superfile2Upload {
            server_origin: None,
            host_header: None,
            app_id: AppId::Personal,
            path: remote_path.clone(),
            uploadid: "UPLOAD_ID_EXAMPLE".into(),
            partseq: 0,
            partoffset: 0,
            chunk_bytes: payload,
        },
        now,
        3,
    )?;
    let part_commit = client.prepare_at(
        &PartCommit {
            path: remote_path.clone(),
            uploadid: "UPLOAD_ID_EXAMPLE".into(),
            part_info: vec![PartCommitEntry {
                part_id: 0,
                part_md5: content_md5,
                part_crc32: u64::from(part_crc32),
                part_size: file_size,
            }],
        },
        now,
        4,
    )?;
    let commit = client.prepare_at(
        &CreateCommit {
            path: remote_path,
            target_path: None,
            size: file_size,
            isdir: false,
            uploadid: Some("UPLOAD_ID_EXAMPLE".into()),
            block_list,
            rtype: UploadRtype::Rename,
            local_ctime: Some(now),
            local_mtime: Some(now),
        },
        now,
        5,
    )?;

    for (step, wire) in [
        ("1. RapidUpload", rapid),
        ("2. Precreate", precreate),
        ("3. Superfile2Upload", superfile),
        ("4. PartCommit", part_commit),
        ("5. CreateCommit", commit),
    ] {
        println!("\n{step}: {} {}", wire.method, wire.url);
    }

    Ok(())
}
