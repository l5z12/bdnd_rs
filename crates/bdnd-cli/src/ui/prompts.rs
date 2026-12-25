//! Interactive terminal prompts backed by `inquire` (safe for non-TTY scripts & `--json`).

use crate::ui::theme::parse_cookie_header;
use bdnd::{Error, Result};
use inquire::ui::{Color, RenderConfig, Styled};
use inquire::{Confirm, Password, PasswordDisplayMode, Select, Text};
use std::io::IsTerminal;

pub(crate) fn render_config() -> RenderConfig<'static> {
    RenderConfig {
        prompt_prefix: Styled::new("?").with_fg(Color::LightCyan),
        answered_prompt_prefix: Styled::new("✓").with_fg(Color::LightGreen),
        highlighted_option_prefix: Styled::new("❯").with_fg(Color::LightCyan),
        ..RenderConfig::default()
    }
}

/// Build a fixed-choice [`Select`] menu with filtering disabled and a matching help message
/// (`inquire 0.9.5` keeps `"type to filter"` in `DEFAULT_HELP_MESSAGE` even when disabled).
pub(crate) fn select<'a, T: std::fmt::Display>(message: &'a str, options: Vec<T>) -> Select<'a, T> {
    Select::new(message, options)
        .without_filtering()
        .with_help_message("↑↓ to move, enter to select")
        .with_render_config(render_config())
}

/// Prompt for confirmation unless `yes_flag` is set. Never hangs in non-TTY scripts.
pub fn prompt_confirm(message: &str, yes_flag: bool, as_json: bool) -> Result<bool> {
    if yes_flag {
        return Ok(true);
    }
    if as_json || !std::io::stdin().is_terminal() {
        return Err(Error::Config(
            "confirmation required in non-interactive mode (pass --yes to proceed)".into(),
        ));
    }
    Confirm::new(message)
        .with_default(false)
        .with_render_config(render_config())
        .prompt()
        .map_err(|_| Error::Cancelled)
}

/// Prompt interactively for a share passcode.
pub fn prompt_text(message: &str) -> Result<String> {
    if !std::io::stdin().is_terminal() {
        return Err(Error::Config(format!(
            "missing required input in non-interactive mode: {message}"
        )));
    }
    Text::new(message)
        .with_render_config(render_config())
        .prompt()
        .map_err(|_| Error::Cancelled)
}

/// Prompt interactively for `BDUSS` and Netdisk `STOKEN` (or a full pasted `Cookie:` header).
pub fn prompt_cookies() -> Result<(String, String)> {
    if !std::io::stdin().is_terminal() {
        return Err(Error::Config(
            "missing --bduss / --stoken (or BDND_BDUSS / BDND_STOKEN) in non-interactive mode"
                .into(),
        ));
    }
    let choices = vec![
        "Enter BDUSS and STOKEN separately (masked)",
        "Paste full browser Cookie header",
    ];
    let choice = select("How would you like to provide cookies?", choices)
        .prompt()
        .map_err(|_| Error::Cancelled)?;

    if choice.starts_with("Paste") {
        let header = Password::new("Paste Cookie header:")
            .with_display_mode(PasswordDisplayMode::Masked)
            .without_confirmation()
            .with_render_config(render_config())
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let (bduss, stoken, _) = parse_cookie_header(&header);
        let bduss = bduss.ok_or_else(|| Error::Config("Cookie header is missing BDUSS".into()))?;
        let stoken =
            stoken.ok_or_else(|| Error::Config("Cookie header is missing STOKEN".into()))?;
        Ok((bduss, stoken))
    } else {
        let bduss = Password::new("BDUSS:")
            .with_display_mode(PasswordDisplayMode::Masked)
            .without_confirmation()
            .with_render_config(render_config())
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        let stoken = Password::new("Netdisk STOKEN:")
            .with_display_mode(PasswordDisplayMode::Masked)
            .without_confirmation()
            .with_render_config(render_config())
            .prompt()
            .map_err(|_| Error::Cancelled)?;
        Ok((bduss, stoken))
    }
}

/// Prompt interactively for Passport `BDUSS` and `ptoken` (masked).
pub fn prompt_passport() -> Result<(String, String)> {
    if !std::io::stdin().is_terminal() {
        return Err(Error::Config(
            "missing --bduss / --ptoken (or BDND_BDUSS / BDND_PTOKEN) in non-interactive mode"
                .into(),
        ));
    }
    let bduss = Password::new("BDUSS:")
        .with_display_mode(PasswordDisplayMode::Masked)
        .without_confirmation()
        .with_render_config(render_config())
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    let ptoken = Password::new("Passport ptoken:")
        .with_display_mode(PasswordDisplayMode::Masked)
        .without_confirmation()
        .with_render_config(render_config())
        .prompt()
        .map_err(|_| Error::Cancelled)?;
    Ok((bduss, ptoken))
}
