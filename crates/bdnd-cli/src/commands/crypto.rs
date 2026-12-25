use crate::cli::CryptoCommand;
use crate::ui::theme::{format_bytes, parse_byte_size, print_json};
use bdnd::{Result, generate_random_devuid};
use bdnd_core::crypto::{DevUid, PcGuid, compute_upload_chunk_size, decrypt_sign_key};
use bdnd_core::types::Platform;
use md5::{Digest, Md5};
use serde_json::json;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

const IO_BUF_SIZE: usize = 64 * 1024;
const SLICE_MD5_BYTES: usize = 256 * 1024;

fn stream_md5(path: &Path, max_bytes: Option<usize>) -> Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(IO_BUF_SIZE, file);
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; IO_BUF_SIZE];
    let mut remaining = max_bytes;
    loop {
        let to_read = match remaining {
            Some(0) => break,
            Some(r) => r.min(buf.len()),
            None => buf.len(),
        };
        let n = reader.read(&mut buf[..to_read])?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        if let Some(ref mut r) = remaining {
            *r -= n;
        }
    }
    Ok(hex::encode(hasher.finalize()))
}

fn stream_crc32(path: &Path) -> Result<u32> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(IO_BUF_SIZE, file);
    let mut hasher = crc32fast::Hasher::new();
    let mut buf = vec![0u8; IO_BUF_SIZE];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize())
}

pub fn run(action: CryptoCommand, as_json: bool) -> Result<()> {
    match action {
        CryptoCommand::Devuid {
            pc_code,
            cpu,
            disk,
            mac,
            vol,
        } => {
            let devuid = if let Some(code) = pc_code {
                DevUid::generate(
                    &code,
                    &PcGuid {
                        cpu,
                        disk,
                        mac,
                        vol,
                    },
                )?
            } else {
                generate_random_devuid(Platform::Windows)?
            };
            if as_json {
                print_json(&json!({ "devuid": devuid.as_str() }))
            } else {
                println!("{devuid}");
                Ok(())
            }
        }
        CryptoCommand::ChunkSize { size } => {
            let file_size = parse_byte_size(&size)
                .map_err(|e| bdnd::Error::Config(format!("invalid size `{size}`: {e}")))?;
            let chunk_size = compute_upload_chunk_size(file_size);
            if as_json {
                print_json(&json!({
                    "file_size": file_size,
                    "chunk_size": chunk_size,
                    "chunk_size_human": format_bytes(chunk_size),
                }))
            } else {
                println!("{chunk_size} ({})", format_bytes(chunk_size));
                Ok(())
            }
        }
        CryptoCommand::Md5 { path } => {
            let digest = stream_md5(&path, None)?;
            if as_json {
                print_json(&json!({ "path": path, "md5": digest }))
            } else {
                println!("{digest}");
                Ok(())
            }
        }
        CryptoCommand::SliceMd5 { path } => {
            let digest = stream_md5(&path, Some(SLICE_MD5_BYTES))?;
            if as_json {
                print_json(&json!({ "path": path, "slice_md5": digest }))
            } else {
                println!("{digest}");
                Ok(())
            }
        }
        CryptoCommand::Crc32 { path } => {
            let crc = stream_crc32(&path)?;
            if as_json {
                print_json(
                    &json!({ "path": path, "crc32": crc, "crc32_hex": format!("{crc:08x}") }),
                )
            } else {
                println!("{crc:#010x} ({crc})");
                Ok(())
            }
        }
        CryptoCommand::SignKey { uk, uinfo } => {
            let key = decrypt_sign_key(uk, &uinfo)?;
            if as_json {
                print_json(&json!({ "uk": uk, "sign_key": key }))
            } else {
                println!("{key}");
                Ok(())
            }
        }
    }
}
