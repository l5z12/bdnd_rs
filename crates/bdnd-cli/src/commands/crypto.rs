use crate::cli::CryptoCommand;
use crate::output::{format_bytes, parse_byte_size, print_json};
use bdnd::{Result, generate_random_devuid};
use bdnd_core::crypto::{
    DevUid, PcGuid, compute_part_crc32, compute_slice_md5, compute_upload_chunk_size,
    decrypt_sign_key, md5_hex_lower,
};
use bdnd_core::types::Platform;
use serde_json::json;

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
            let data = std::fs::read(&path)?;
            let digest = md5_hex_lower(&data);
            if as_json {
                print_json(&json!({ "path": path, "md5": digest.as_str() }))
            } else {
                println!("{digest}");
                Ok(())
            }
        }
        CryptoCommand::SliceMd5 { path } => {
            let data = std::fs::read(&path)?;
            let digest = compute_slice_md5(&data);
            if as_json {
                print_json(&json!({ "path": path, "slice_md5": digest.as_str() }))
            } else {
                println!("{digest}");
                Ok(())
            }
        }
        CryptoCommand::Crc32 { path } => {
            let data = std::fs::read(&path)?;
            let crc = compute_part_crc32(&data);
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
