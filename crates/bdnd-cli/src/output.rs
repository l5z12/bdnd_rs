//! Terminal formatting helpers: byte sizes, secret masking, aligned tables, JSON output, and
//! `indicatif` progress bars implementing [`TransferObserver`].

use bdnd::{TransferEvent, TransferObserver};
use indicatif::{ProgressBar, ProgressStyle};
use serde::Serialize;
use std::sync::Mutex;

/// Format a byte count into a compact human-readable string (e.g. `4.0 MiB`).
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx + 1 < UNITS.len() {
        val /= 1024.0;
        idx += 1;
    }
    format!("{val:.2} {}", UNITS[idx])
}

/// Parse a byte size string supporting binary/decimal suffixes (`K`, `KiB`, `M`, `MiB`, `G`, `GiB`).
pub fn parse_byte_size(raw: &str) -> Result<u64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("empty size".to_owned());
    }
    let split = trimmed
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(trimmed.len());
    let num_str = &trimmed[..split];
    let suffix = trimmed[split..].trim().to_ascii_lowercase();
    let num: f64 = num_str
        .parse()
        .map_err(|_| format!("invalid number `{num_str}`"))?;
    if num < 0.0 {
        return Err("size must be non-negative".to_owned());
    }
    let mult: f64 = match suffix.as_str() {
        "" | "b" => 1.0,
        "k" | "kb" => 1_000.0,
        "kib" => 1_024.0,
        "m" | "mb" => 1_000_000.0,
        "mib" => 1_048_576.0,
        "g" | "gb" => 1_000_000_000.0,
        "gib" => 1_073_741_824.0,
        "t" | "tb" => 1_000_000_000_000.0,
        "tib" => 1_099_511_627_776.0,
        other => return Err(format!("unknown unit `{other}`")),
    };
    Ok((num * mult) as u64)
}

/// Mask a secret token leaving only a short prefix and suffix visible.
pub fn mask_secret(s: &str) -> String {
    if s.is_empty() {
        return "<empty>".to_owned();
    }
    if s.len() <= 8 {
        return "***".to_owned();
    }
    format!("{}...{}", &s[..4], &s[s.len() - 4..])
}

/// Print a value as pretty JSON to stdout.
pub fn print_json<T: Serialize + ?Sized>(val: &T) -> bdnd::Result<()> {
    let text = serde_json::to_string_pretty(val)
        .map_err(|e| bdnd::Error::Core(bdnd_core::Error::Json(e)))?;
    println!("{text}");
    Ok(())
}

/// Print aligned plain-text columns with optional header row.
pub fn print_table(headers: &[&str], rows: &[Vec<String>]) {
    if rows.is_empty() {
        return;
    }
    let cols = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(cols) {
            widths[i] = widths[i].max(cell.len());
        }
    }
    let fmt_row = |cells: &[String]| -> String {
        cells
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if i + 1 == cols {
                    c.clone()
                } else {
                    format!("{c:<width$}", width = widths[i])
                }
            })
            .collect::<Vec<_>>()
            .join("  ")
    };
    let hdr: Vec<String> = headers.iter().map(|h| (*h).to_owned()).collect();
    println!("{}", fmt_row(&hdr));
    let sep: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
    println!("{}", fmt_row(&sep));
    for row in rows {
        println!("{}", fmt_row(row));
    }
}

/// [`TransferObserver`] backed by an `indicatif::ProgressBar` (hidden in `--json` mode).
pub struct IndicatifObserver {
    silent: bool,
    bar: Mutex<Option<ProgressBar>>,
}

impl IndicatifObserver {
    pub fn new(silent: bool) -> Self {
        Self {
            silent,
            bar: Mutex::new(None),
        }
    }

    fn ensure_bar(&self, total: u64, msg: &str) {
        if self.silent {
            return;
        }
        let mut slot = self.bar.lock().expect("progress bar mutex");
        if slot.is_none() {
            let pb = ProgressBar::new(total);
            let style = ProgressStyle::with_template(
                "{msg} [{bar:32.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, {eta})",
            )
            .unwrap_or_else(|_| ProgressStyle::default_bar())
            .progress_chars("=>-");
            pb.set_style(style);
            pb.set_message(msg.to_owned());
            *slot = Some(pb);
        } else if let Some(ref pb) = *slot {
            pb.set_length(total);
            pb.set_message(msg.to_owned());
        }
    }
}

impl TransferObserver for IndicatifObserver {
    fn on_event(&self, event: TransferEvent) {
        if self.silent {
            return;
        }
        match event {
            TransferEvent::UploadHashing { remote_path, .. } => {
                eprintln!("Hashing {remote_path}...");
            }
            TransferEvent::UploadRapidHit { remote_path, fs_id } => {
                eprintln!("Rapid upload hit for {remote_path} (fs_id={fs_id})");
            }
            TransferEvent::UploadPrecreated {
                remote_path,
                total_parts,
                missing_parts,
                ..
            } => {
                eprintln!(
                    "Uploading {remote_path} ({missing_parts}/{total_parts} chunks remaining)..."
                );
            }
            TransferEvent::UploadPartDone {
                remote_path,
                bytes_done,
                total_bytes,
                ..
            } => {
                self.ensure_bar(total_bytes, &remote_path);
                if let Some(ref pb) = *self.bar.lock().expect("progress bar mutex") {
                    pb.set_position(bytes_done);
                }
            }
            TransferEvent::UploadCompleted { remote_path, .. } => {
                if let Some(pb) = self.bar.lock().expect("progress bar mutex").take() {
                    pb.finish_with_message(format!("Uploaded {remote_path}"));
                }
            }
            TransferEvent::DownloadLocated {
                remote_path,
                total_bytes,
                encrypted,
                mirror_count,
            } => {
                let enc_label = if encrypted { ", encrypted" } else { "" };
                eprintln!(
                    "Downloading {remote_path} ({}{enc_label}, {mirror_count} mirror(s))...",
                    format_bytes(total_bytes)
                );
                self.ensure_bar(total_bytes, &remote_path);
            }
            TransferEvent::DownloadRangeDone {
                remote_path,
                bytes_done,
                total_bytes,
                ..
            } => {
                self.ensure_bar(total_bytes, &remote_path);
                if let Some(ref pb) = *self.bar.lock().expect("progress bar mutex") {
                    pb.set_position(bytes_done);
                }
            }
            TransferEvent::DownloadMirrorFallback {
                failed_url, reason, ..
            } => {
                eprintln!("Mirror failed ({reason}): {failed_url}; trying next mirror...");
            }
            TransferEvent::DownloadVerifying { remote_path } => {
                if let Some(ref pb) = *self.bar.lock().expect("progress bar mutex") {
                    pb.set_message(format!("Verifying MD5 {remote_path}..."));
                }
            }
            TransferEvent::DownloadCompleted { remote_path, .. } => {
                if let Some(pb) = self.bar.lock().expect("progress bar mutex").take() {
                    pb.finish_with_message(format!("Downloaded {remote_path}"));
                }
            }
        }
    }
}
