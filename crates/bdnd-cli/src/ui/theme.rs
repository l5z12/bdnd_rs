//! Semantic ANSI palette, formatting helpers, secret masking, and cookie header parsing.

use bdnd_core::types::VipType;
use chrono::{DateTime, Local, Utc};
use owo_colors::OwoColorize;
use serde::Serialize;
use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use unicode_width::UnicodeWidthChar;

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

/// Compute terminal display column width of `s`, ignoring ANSI CSI escape sequences and
/// accounting for wide (e.g. CJK) Unicode characters.
pub fn visible_width(s: &str) -> usize {
    let mut width = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for esc in chars.by_ref() {
                if ('@'..='~').contains(&esc) {
                    break;
                }
            }
            continue;
        }
        width += UnicodeWidthChar::width(c).unwrap_or(0);
    }
    width
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for esc in chars.by_ref() {
                if ('@'..='~').contains(&esc) {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn wrap_to_width(text: &str, max_cols: usize) -> Vec<String> {
    if max_cols == 0 || visible_width(text) <= max_cols {
        return vec![text.to_owned()];
    }
    let plain = strip_ansi(text);
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut cur_w = 0usize;
    for ch in plain.chars() {
        if ch == '\n' {
            lines.push(std::mem::take(&mut current));
            cur_w = 0;
            continue;
        }
        let cw = UnicodeWidthChar::width(ch).unwrap_or(0);
        if cur_w + cw > max_cols && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            cur_w = 0;
        }
        current.push(ch);
        cur_w += cw;
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// Render a full rounded key-value summary card, auto-sized to its contents and optionally
/// clamped/wrapped to `max_width` terminal columns.
pub fn render_kv_card(title: &str, pairs: &[(&str, String)], max_width: Option<usize>) -> String {
    let styled = colors_enabled();
    let key_width = pairs
        .iter()
        .map(|(k, _)| visible_width(k))
        .max()
        .unwrap_or(0);
    let max_val_w = pairs
        .iter()
        .map(|(_, v)| visible_width(v))
        .max()
        .unwrap_or(0);

    // Inner width excludes the left `╭`/`│`/`╰` and right `╮`/`│`/`╯` border chars.
    let title_inner = visible_width(title) + 4; // `─ {title} ─`
    let content_inner = 2 + key_width + 2 + max_val_w + 2;
    let desired_inner = title_inner.max(content_inner).max(42);
    let inner_width = match max_width {
        Some(mw) => {
            let cap = mw.saturating_sub(2);
            desired_inner.min(cap).max(title_inner.min(cap))
        }
        None => desired_inner,
    };

    let min_val_budget = 1usize;
    let val_budget = inner_width
        .saturating_sub(key_width + 6)
        .max(min_val_budget);

    let paint_border = |s: &str| -> String {
        if styled {
            s.cyan().to_string()
        } else {
            s.to_owned()
        }
    };

    let mut out = String::new();

    // Top border: `╭─ {title} {─...─}╮`
    let title_disp = if styled {
        title.cyan().bold().to_string()
    } else {
        title.to_owned()
    };
    let fill_len = inner_width.saturating_sub(visible_width(title) + 3);
    out.push_str(&format!(
        "{} {title_disp} {}\n",
        paint_border("╭─"),
        paint_border(&format!("{}╮", "─".repeat(fill_len))),
    ));

    let pipe = paint_border("│");
    let blank_key = " ".repeat(key_width);

    for (k, v) in pairs {
        let chunks = wrap_to_width(v, val_budget);
        for (i, chunk) in chunks.iter().enumerate() {
            let key_col = if i == 0 {
                let pad = " ".repeat(key_width.saturating_sub(visible_width(k)));
                if styled {
                    format!("{}{pad}", k.bright_black())
                } else {
                    format!("{k}{pad}")
                }
            } else {
                blank_key.clone()
            };
            let used = 2 + key_width + 2 + visible_width(chunk) + 2;
            let right_pad = " ".repeat(inner_width.saturating_sub(used));
            out.push_str(&format!("{pipe}  {key_col}  {chunk}{right_pad}  {pipe}\n"));
        }
    }

    // Bottom border: `╰{─...─}╯`
    out.push_str(&paint_border(&format!("╰{}╯", "─".repeat(inner_width))));
    out
}

/// Print a styled key-value summary card with rounded box borders.
pub fn print_kv_card(title: &str, pairs: &[(&str, String)]) {
    let max_width = crossterm::terminal::size()
        .ok()
        .map(|(w, _)| usize::from(w));
    println!("{}", render_kv_card(title, pairs, max_width));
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

#[cfg(test)]
mod tests {
    use super::{format_quota_bar, render_kv_card, visible_width};

    #[test]
    fn test_kv_card_borders_align_wide_and_narrow() {
        let pairs = vec![
            (
                "devuid",
                "BDIMXV2-O_E63BD85F1A2B4BC983ADFD0E5DD0C963-C_0-D_0-M_06FB29CD5802-V_CAFAD878"
                    .to_owned(),
            ),
            (
                "user_agent",
                "netdisk;8.11.2.101;PC;PC-Windows;10.0.22631;WindowsBaiduYunGuanJia".to_owned(),
            ),
            ("name", "我的备份文档.pdf".to_owned()),
            ("quota", format!("{}  50.0%", format_quota_bar(50, 100, 16))),
            ("styled", "\x1b[90mnot signed in yet\x1b[0m".to_owned()),
        ];

        let wide = render_kv_card("Device & Client Configuration", &pairs, None);
        let widths: Vec<usize> = wide.lines().map(visible_width).collect();
        assert!(widths.iter().all(|&w| w == widths[0]), "widths={widths:?}");
        assert!(wide.lines().next().unwrap().ends_with('╮'));
        assert!(wide.lines().last().unwrap().ends_with('╯'));

        let narrow = render_kv_card("Device & Client Configuration", &pairs, Some(52));
        let n_widths: Vec<usize> = narrow.lines().map(visible_width).collect();
        assert!(
            n_widths.iter().all(|&w| w == n_widths[0] && w <= 52),
            "narrow widths={n_widths:?}"
        );
        assert!(
            narrow.lines().count() > pairs.len() + 2,
            "long lines should wrap cleanly"
        );
    }
}
