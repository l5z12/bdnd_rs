//! Interactive terminal prompts with instant keyboard shortcuts (`1`-`9`, `j`/`k`, `y`/`n`,
//! `Esc`/`q`/`Ctrl-C`), backed by `crossterm` for fixed-choice menus and `inquire` for text and
//! masked password inputs. Safe for non-TTY scripts & `--json`.

use crate::ui::theme::{colors_enabled, parse_cookie_header};
use bdnd::{Error, Result};
use crossterm::cursor::{Hide, MoveToColumn, MoveUp, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{Clear, ClearType, disable_raw_mode, enable_raw_mode};
use inquire::ui::{Color, RenderConfig, Styled};
use inquire::{Password, PasswordDisplayMode, Text};
use owo_colors::OwoColorize;
use std::fmt::Display;
use std::io::{self, IsTerminal, Write};

pub(crate) fn render_config() -> RenderConfig<'static> {
    RenderConfig {
        prompt_prefix: Styled::new("?").with_fg(Color::LightCyan),
        answered_prompt_prefix: Styled::new("✓").with_fg(Color::LightGreen),
        highlighted_option_prefix: Styled::new("❯").with_fg(Color::LightCyan),
        ..RenderConfig::default()
    }
}

struct RawModeGuard;

impl RawModeGuard {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;
        let _ = execute!(io::stderr(), Hide);
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stderr(), Show);
        let _ = disable_raw_mode();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectOutcome {
    Move(usize),
    Submit(usize),
    Cancel,
}

fn is_ctrl_c(key: &KeyEvent) -> bool {
    (key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c' | 'C')))
        || key.code == KeyCode::Char('\x03')
}

fn select_key_action(key: KeyEvent, current: usize, len: usize) -> Option<SelectOutcome> {
    if len == 0 {
        return None;
    }
    let is_press = key.kind == KeyEventKind::Press;
    let is_press_or_repeat = matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat);

    if is_press && is_ctrl_c(&key) {
        return Some(SelectOutcome::Cancel);
    }

    if is_press_or_repeat {
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                return Some(SelectOutcome::Move((current + 1) % len));
            }
            KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return Some(SelectOutcome::Move((current + 1) % len));
            }
            KeyCode::Up | KeyCode::Char('k') => {
                return Some(SelectOutcome::Move((current + len - 1) % len));
            }
            KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return Some(SelectOutcome::Move((current + len - 1) % len));
            }
            KeyCode::Home | KeyCode::Char('g') => return Some(SelectOutcome::Move(0)),
            KeyCode::End | KeyCode::Char('G') => return Some(SelectOutcome::Move(len - 1)),
            _ => {}
        }
    }

    if !is_press {
        return None;
    }

    match key.code {
        KeyCode::Enter | KeyCode::Char(' ') => Some(SelectOutcome::Submit(current)),
        KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => Some(SelectOutcome::Cancel),
        KeyCode::Char(d @ '1'..='9') => {
            let idx = (d as u8 - b'1') as usize;
            if idx < len {
                Some(SelectOutcome::Submit(idx))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn confirm_key_action(key: KeyEvent, default: bool) -> Option<Result<bool>> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    if is_ctrl_c(&key) {
        return Some(Err(Error::Cancelled));
    }
    match key.code {
        KeyCode::Char('y') | KeyCode::Char('Y') => Some(Ok(true)),
        KeyCode::Char('n') | KeyCode::Char('N') => Some(Ok(false)),
        KeyCode::Enter => Some(Ok(default)),
        KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => Some(Err(Error::Cancelled)),
        _ => None,
    }
}

fn draw_select_menu<T: Display>(
    w: &mut impl Write,
    message: &str,
    options: &[T],
    cursor: usize,
    styled: bool,
) -> io::Result<()> {
    let prefix = if styled {
        "?".bright_cyan().bold().to_string()
    } else {
        "?".to_owned()
    };
    writeln!(w, "{prefix} {message}\r")?;
    for (i, opt) in options.iter().enumerate() {
        let num = i + 1;
        let badge = if i < 9 {
            format!("[{num}] ")
        } else {
            "    ".to_owned()
        };
        if i == cursor {
            if styled {
                writeln!(
                    w,
                    "{} {}{}\r",
                    "❯".cyan().bold(),
                    badge.cyan().bold(),
                    opt.to_string().cyan().bold()
                )?;
            } else {
                writeln!(w, "❯ {badge}{opt}\r")?;
            }
        } else if styled {
            writeln!(w, "  {}{opt}\r", badge.bright_black())?;
        } else {
            writeln!(w, "  {badge}{opt}\r")?;
        }
    }
    let max_digit = options.len().min(9);
    let hint = format!("↑↓/jk move · 1-{max_digit} select · Enter confirm · Esc/q cancel");
    if styled {
        write!(w, "{}", hint.bright_black())?;
    } else {
        write!(w, "{hint}")?;
    }
    w.flush()
}

/// Interactive single-choice menu supporting `1`-`9` instant selection, `↑↓`/`j`/`k`/`g`/`G`,
/// `Enter`/`Space`, and `Esc`/`q`/`Ctrl-C`. Returns the selected index.
pub(crate) fn select_with_default<T: Display>(
    message: &str,
    options: &[T],
    default_idx: usize,
) -> Result<usize> {
    if options.is_empty() {
        return Err(Error::Config("select menu has no options".into()));
    }
    if !io::stdin().is_terminal() {
        return Err(Error::Config(format!(
            "interactive selection required in non-interactive mode: {message}"
        )));
    }
    let styled = colors_enabled() || io::stderr().is_terminal();
    let mut cursor = default_idx.min(options.len() - 1);
    let total_lines = (options.len() + 1) as u16; // header + options; hint shares last line
    let mut err = io::stderr();

    let _guard = RawModeGuard::enter()?;
    draw_select_menu(&mut err, message, options, cursor, styled)?;

    let outcome = loop {
        match event::read()? {
            Event::Key(key) => match select_key_action(key, cursor, options.len()) {
                Some(SelectOutcome::Move(next)) => {
                    cursor = next;
                    execute!(
                        err,
                        MoveUp(total_lines),
                        MoveToColumn(0),
                        Clear(ClearType::FromCursorDown)
                    )?;
                    draw_select_menu(&mut err, message, options, cursor, styled)?;
                }
                Some(SelectOutcome::Submit(idx)) => break Ok(idx),
                Some(SelectOutcome::Cancel) => break Err(Error::Cancelled),
                None => {}
            },
            Event::Resize(_, _) => {
                execute!(
                    err,
                    MoveUp(total_lines),
                    MoveToColumn(0),
                    Clear(ClearType::FromCursorDown)
                )?;
                draw_select_menu(&mut err, message, options, cursor, styled)?;
            }
            _ => {}
        }
    };

    execute!(
        err,
        MoveUp(total_lines),
        MoveToColumn(0),
        Clear(ClearType::FromCursorDown)
    )?;
    drop(_guard);

    match outcome {
        Ok(idx) => {
            if styled {
                writeln!(
                    err,
                    "{} {message} {}",
                    "✓".bright_green().bold(),
                    options[idx].to_string().cyan()
                )?;
            } else {
                writeln!(err, "✓ {message} {}", options[idx])?;
            }
            Ok(idx)
        }
        Err(e) => Err(e),
    }
}

/// Interactive single-choice menu starting at index `0`.
pub(crate) fn select<T: Display>(message: &str, options: &[T]) -> Result<usize> {
    select_with_default(message, options, 0)
}

/// Single-keypress confirmation prompt (`y`/`n`, `Enter` = `default`, `Esc`/`q`/`Ctrl-C` cancels).
pub(crate) fn confirm(message: &str, default: bool) -> Result<bool> {
    if !io::stdin().is_terminal() {
        return Err(Error::Config(
            "confirmation required in non-interactive mode (pass --yes to proceed)".into(),
        ));
    }
    let styled = colors_enabled() || io::stderr().is_terminal();
    let tag = if default { "[Y/n]" } else { "[y/N]" };
    let mut err = io::stderr();

    let _guard = RawModeGuard::enter()?;
    if styled {
        writeln!(
            err,
            "{} {message} {}\r",
            "?".bright_cyan().bold(),
            tag.bright_black()
        )?;
        write!(
            err,
            "{}",
            "(y/n, Enter=default, Esc/q=cancel)".bright_black()
        )?;
    } else {
        writeln!(err, "? {message} {tag}\r")?;
        write!(err, "(y/n, Enter=default, Esc/q=cancel)")?;
    }
    err.flush()?;

    let res = loop {
        if let Event::Key(key) = event::read()?
            && let Some(action) = confirm_key_action(key, default)
        {
            break action;
        }
    };

    execute!(
        err,
        MoveUp(1),
        MoveToColumn(0),
        Clear(ClearType::FromCursorDown)
    )?;
    drop(_guard);

    match res {
        Ok(val) => {
            let label = if val { "Yes" } else { "No" };
            if styled {
                writeln!(
                    err,
                    "{} {message} {}",
                    "✓".bright_green().bold(),
                    label.cyan()
                )?;
            } else {
                writeln!(err, "✓ {message} {label}")?;
            }
            Ok(val)
        }
        Err(e) => Err(e),
    }
}

/// Prompt for confirmation unless `yes_flag` is set. Never hangs in non-TTY scripts.
pub fn prompt_confirm(message: &str, yes_flag: bool, as_json: bool) -> Result<bool> {
    if yes_flag {
        return Ok(true);
    }
    if as_json || !io::stdin().is_terminal() {
        return Err(Error::Config(
            "confirmation required in non-interactive mode (pass --yes to proceed)".into(),
        ));
    }
    confirm(message, false)
}

/// Prompt interactively for text input.
pub fn prompt_text(message: &str) -> Result<String> {
    if !io::stdin().is_terminal() {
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
    if !io::stdin().is_terminal() {
        return Err(Error::Config(
            "missing --bduss / --stoken (or BDND_BDUSS / BDND_STOKEN) in non-interactive mode"
                .into(),
        ));
    }
    let choices = [
        "Enter BDUSS and STOKEN separately (masked)",
        "Paste full browser Cookie header",
    ];
    let idx = select("How would you like to provide cookies?", &choices)?;

    if idx == 1 {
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
    if !io::stdin().is_terminal() {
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

#[cfg(test)]
mod tests {
    use super::{SelectOutcome, confirm_key_action, select_key_action};
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

    fn press(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn test_select_key_action_shortcuts() {
        assert_eq!(
            select_key_action(press(KeyCode::Char('1')), 0, 3),
            Some(SelectOutcome::Submit(0))
        );
        assert_eq!(
            select_key_action(press(KeyCode::Char('3')), 0, 3),
            Some(SelectOutcome::Submit(2))
        );
        assert_eq!(select_key_action(press(KeyCode::Char('4')), 0, 3), None);
        assert_eq!(
            select_key_action(press(KeyCode::Char('j')), 2, 3),
            Some(SelectOutcome::Move(0))
        );
        assert_eq!(
            select_key_action(press(KeyCode::Char('k')), 0, 3),
            Some(SelectOutcome::Move(2))
        );
        assert_eq!(
            select_key_action(press(KeyCode::Char('g')), 2, 3),
            Some(SelectOutcome::Move(0))
        );
        assert_eq!(
            select_key_action(press(KeyCode::Char('G')), 0, 3),
            Some(SelectOutcome::Move(2))
        );
        assert_eq!(
            select_key_action(press(KeyCode::Char(' ')), 1, 3),
            Some(SelectOutcome::Submit(1))
        );
        assert_eq!(
            select_key_action(press(KeyCode::Esc), 0, 3),
            Some(SelectOutcome::Cancel)
        );
        assert_eq!(
            select_key_action(press(KeyCode::Char('q')), 0, 3),
            Some(SelectOutcome::Cancel)
        );
        assert_eq!(
            select_key_action(
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                0,
                3
            ),
            Some(SelectOutcome::Cancel)
        );
        // Key release events must be ignored (Windows crossterm emits them).
        let mut release = press(KeyCode::Char('1'));
        release.kind = KeyEventKind::Release;
        assert_eq!(select_key_action(release, 0, 3), None);
    }

    #[test]
    fn test_confirm_key_action_shortcuts() {
        assert!(matches!(
            confirm_key_action(press(KeyCode::Char('y')), false),
            Some(Ok(true))
        ));
        assert!(matches!(
            confirm_key_action(press(KeyCode::Char('n')), true),
            Some(Ok(false))
        ));
        assert!(matches!(
            confirm_key_action(press(KeyCode::Enter), true),
            Some(Ok(true))
        ));
        assert!(matches!(
            confirm_key_action(press(KeyCode::Esc), true),
            Some(Err(_))
        ));
        assert!(matches!(
            confirm_key_action(
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                true
            ),
            Some(Err(_))
        ));
        let mut release = press(KeyCode::Char('y'));
        release.kind = KeyEventKind::Release;
        assert!(confirm_key_action(release, false).is_none());
    }
}
