//! Semantic ANSI palette, formatting helpers, secret masking, and cookie header parsing.

use bdnd_core::types::VipType;
use chrono::{DateTime, Local, Utc};
use owo_colors::OwoColorize;
use serde::Serialize;
use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};

static COLOR_ENABLED: AtomicBool = AtomicBool::new(false);

/// Initialize global color state (respecting `--no-color`, `--json`, `NO_COLOR`, and TTY status).
pub fn init_color(disable: bool) {
    let enabled =
        !disable && std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal();
    COLOR_ENABLED.store(enabled, Ordering::Relaxed);
}

/// Whether ANSI styling is currently enabled for terminal output.
pub fn colors_enabled() -> bool {
    COLOR_ENABLED.load(Ordering::Relaxed)
}

pub fn success(text: &str) -> String {
    if colors_enabled() {
        text.green().bold().to_string()
    } else {
        text.to_owned()
    }
}

pub fn error(text: &str) -> String {
    if colors_enabled() {
        text.red().bold().to_string()
    } else {
        text.to_owned()
    }
}

pub fn warn(text: &str) -> String {
    if colors_enabled() {
        text.yellow().bold().to_string()
    } else {
        text.to_owned()
    }
}

pub fn info(text: &str) -> String {
    if colors_enabled() {
        text.cyan().to_string()
    } else {
        text.to_owned()
    }
}

pub fn accent(text: &str) -> String {
    if colors_enabled() {
        text.cyan().bold().to_string()
    } else {
        text.to_owned()
    }
}

pub fn muted(text: &str) -> String {
    if colors_enabled() {
        text.bright_black().to_string()
    } else {
        text.to_owned()
    }
}

pub fn badge_dir() -> String {
    if colors_enabled() {
        "DIR".cyan().bold().to_string()
    } else {
        "DIR".to_owned()
    }
}

pub fn badge_file() -> String {
    if colors_enabled() {
        "FILE".bright_black().to_string()
    } else {
        "FILE".to_owned()
    }
}

pub fn badge_vip(vip: VipType, level: u32) -> String {
    let label = match vip {
        VipType::Svip => format!("SVIP Lv.{level}"),
        VipType::Vip => format!("VIP Lv.{level}"),
        VipType::Normal => "Free".to_owned(),
    };
    if !colors_enabled() {
        return label;
    }
    match vip {
        VipType::Svip => label.yellow().bold().to_string(),
        VipType::Vip => label.magenta().bold().to_string(),
        VipType::Normal => label.bright_black().to_string(),
    }
}

/// Format a byte count into a compact human-readable string (e.g. `4.00 MiB`).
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

/// Format a Unix timestamp in seconds as local `YYYY-MM-DD HH:MM`.
pub fn format_timestamp(secs: u64) -> String {
    if secs == 0 {
        return "-".to_owned();
    }
    let Ok(ts) = i64::try_from(secs) else {
        return "-".to_owned();
    };
    DateTime::<Utc>::from_timestamp(ts, 0)
        .map(|dt| {
            dt.with_timezone(&Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "-".to_owned())
}

/// Format a Unix timestamp in seconds relative to now (`just now`, `5m ago`, `3h ago`, `4d ago`).
#[allow(dead_code)]
pub fn format_relative_time(secs: u64) -> String {
    if secs == 0 {
        return "-".to_owned();
    }
    let now = Utc::now().timestamp();
    let Ok(ts) = i64::try_from(secs) else {
        return "-".to_owned();
    };
    let diff = now.saturating_sub(ts);
    if diff < 0 {
        return format_timestamp(secs);
    }
    if diff < 60 {
        "just now".to_owned()
    } else if diff < 3_600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3_600)
    } else if diff < 86_400 * 30 {
        format!("{}d ago", diff / 86_400)
    } else {
        format_timestamp(secs)
    }
}

/// Render a Unicode quota progress bar (`████████░░░░░░░░`).
pub fn format_quota_bar(used: u64, total: u64, width: usize) -> String {
    let ratio = if total == 0 {
        0.0
    } else {
        (used as f64 / total as f64).clamp(0.0, 1.0)
    };
    let filled = (ratio * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    let fill_str = "█".repeat(filled);
    let empty_str = "░".repeat(empty);
    if !colors_enabled() {
        return format!("[{fill_str}{empty_str}]");
    }
    let colored_fill = if ratio >= 0.90 {
        fill_str.red().to_string()
    } else if ratio >= 0.75 {
        fill_str.yellow().to_string()
    } else {
        fill_str.cyan().to_string()
    };
    format!("{colored_fill}{}", empty_str.bright_black())
}

/// Print a styled key-value summary card with rounded box borders.
pub fn print_kv_card(title: &str, pairs: &[(&str, String)]) {
    let key_width = pairs.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
    let mut header = format!("╭─ {title} ");
    let min_rule = 44usize;
    let hdr_len = title.chars().count() + 4;
    if hdr_len < min_rule {
        header.push_str(&"─".repeat(min_rule - hdr_len));
    }
    if colors_enabled() {
        println!("{}", header.cyan().bold());
    } else {
        println!("{header}");
    }
    let pipe = if colors_enabled() {
        "│".cyan().to_string()
    } else {
        "│".to_owned()
    };
    for (k, v) in pairs {
        let key_disp = if colors_enabled() {
            format!("{k:<key_width$}").bright_black().to_string()
        } else {
            format!("{k:<key_width$}")
        };
        println!("{pipe}  {key_disp}  {v}");
    }
    let footer = format!("╰{}", "─".repeat(min_rule.max(hdr_len) - 1));
    if colors_enabled() {
        println!("{}", footer.cyan());
    } else {
        println!("{footer}");
    }
}

/// Print a value as pretty JSON to stdout.
pub fn print_json<T: Serialize + ?Sized>(val: &T) -> bdnd::Result<()> {
    let text = serde_json::to_string_pretty(val)
        .map_err(|e| bdnd::Error::Core(bdnd_core::Error::Json(e)))?;
    println!("{text}");
    Ok(())
}

/// Extract `(BDUSS, STOKEN, PTOKEN)` from a pasted raw browser `Cookie:` header string.
pub fn parse_cookie_header(raw: &str) -> (Option<String>, Option<String>, Option<String>) {
    let cleaned = raw
        .trim()
        .strip_prefix("Cookie:")
        .or_else(|| raw.trim().strip_prefix("cookie:"))
        .unwrap_or(raw.trim());
    let mut bduss = None;
    let mut stoken = None;
    let mut ptoken = None;
    for part in cleaned.split(';') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if val.is_empty() {
            continue;
        }
        if key.eq_ignore_ascii_case("BDUSS") {
            bduss = Some(val.to_owned());
        } else if key.eq_ignore_ascii_case("STOKEN") {
            stoken = Some(val.to_owned());
        } else if key.eq_ignore_ascii_case("PTOKEN") {
            ptoken = Some(val.to_owned());
        }
    }
    (bduss, stoken, ptoken)
}
