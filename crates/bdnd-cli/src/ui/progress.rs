//! Styled `indicatif` progress bars, multi-progress observer, and async spinners.

use crate::ui::theme::format_bytes;
use bdnd::{TransferEvent, TransferObserver};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::sync::Mutex;
use std::time::Duration;

const SPINNER_TICKS: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Create a styled Braille spinner (hidden when `silent` is `true`, e.g. in `--json` mode).
pub fn spinner(msg: &str, silent: bool) -> ProgressBar {
    if silent {
        return ProgressBar::hidden();
    }
    let pb = ProgressBar::new_spinner();
    let style = ProgressStyle::with_template("{spinner:.cyan.bold} {msg}")
        .unwrap_or_else(|_| ProgressStyle::default_spinner())
        .tick_strings(SPINNER_TICKS);
    pb.set_style(style);
    pb.set_message(msg.to_owned());
    pb.enable_steady_tick(Duration::from_millis(80));
    pb
}

/// [`TransferObserver`] backed by `indicatif::MultiProgress` (silenced in `--json` mode).
pub struct IndicatifObserver {
    silent: bool,
    multi: MultiProgress,
    bar: Mutex<Option<ProgressBar>>,
}

impl IndicatifObserver {
    pub fn new(silent: bool) -> Self {
        Self {
            silent,
            multi: MultiProgress::new(),
            bar: Mutex::new(None),
        }
    }

    fn ensure_bar(&self, prefix: &str, total: u64, msg: &str) {
        if self.silent {
            return;
        }
        let mut slot = self.bar.lock().expect("progress bar mutex");
        if slot.is_none() {
            let pb = self.multi.add(ProgressBar::new(total));
            let style = ProgressStyle::with_template(
                "{prefix:.cyan.bold} {msg} [{bar:30.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, {eta})",
            )
            .unwrap_or_else(|_| ProgressStyle::default_bar())
            .progress_chars("=>-");
            pb.set_style(style);
            pb.set_prefix(prefix.to_owned());
            pb.set_message(msg.to_owned());
            *slot = Some(pb);
        } else if let Some(ref pb) = *slot {
            pb.set_prefix(prefix.to_owned());
            pb.set_length(total);
            pb.set_message(msg.to_owned());
        }
    }

    fn ensure_spinner(&self, prefix: &str, msg: &str) {
        if self.silent {
            return;
        }
        let mut slot = self.bar.lock().expect("progress bar mutex");
        if slot.is_none() {
            let pb = self.multi.add(ProgressBar::new_spinner());
            let style = ProgressStyle::with_template("{prefix:.cyan.bold} {spinner:.cyan} {msg}")
                .unwrap_or_else(|_| ProgressStyle::default_spinner())
                .tick_strings(SPINNER_TICKS);
            pb.set_style(style);
            pb.set_prefix(prefix.to_owned());
            pb.set_message(msg.to_owned());
            pb.enable_steady_tick(Duration::from_millis(80));
            *slot = Some(pb);
        } else if let Some(ref pb) = *slot {
            pb.set_prefix(prefix.to_owned());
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
                self.ensure_spinner("UP", &format!("Hashing {remote_path}..."));
            }
            TransferEvent::UploadRapidHit { remote_path, fs_id } => {
                if let Some(pb) = self.bar.lock().expect("progress bar mutex").take() {
                    pb.finish_and_clear();
                }
                let _ = self.multi.println(format!(
                    "Rapid upload hit for {remote_path} (fs_id={fs_id})"
                ));
            }
            TransferEvent::UploadPrecreated {
                remote_path,
                total_parts,
                missing_parts,
                ..
            } => {
                if let Some(pb) = self.bar.lock().expect("progress bar mutex").take() {
                    pb.finish_and_clear();
                }
                let _ = self.multi.println(format!(
                    "Uploading {remote_path} ({missing_parts}/{total_parts} chunks remaining)..."
                ));
            }
            TransferEvent::UploadPartDone {
                remote_path,
                bytes_done,
                total_bytes,
                ..
            } => {
                self.ensure_bar("UP", total_bytes, &remote_path);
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
                let _ = self.multi.println(format!(
                    "Downloading {remote_path} ({}{enc_label}, {mirror_count} mirror(s))...",
                    format_bytes(total_bytes)
                ));
                self.ensure_bar("DN", total_bytes, &remote_path);
            }
            TransferEvent::DownloadRangeDone {
                remote_path,
                bytes_done,
                total_bytes,
                ..
            } => {
                self.ensure_bar("DN", total_bytes, &remote_path);
                if let Some(ref pb) = *self.bar.lock().expect("progress bar mutex") {
                    pb.set_position(bytes_done);
                }
            }
            TransferEvent::DownloadMirrorFallback {
                failed_url, reason, ..
            } => {
                let _ = self.multi.println(format!(
                    "Mirror failed ({reason}): {failed_url}; trying next mirror..."
                ));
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
