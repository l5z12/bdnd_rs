//! Interactive full-screen Ratatui TUI (`bdnd` / `bdnd tui`).

mod actions;
pub mod state;
pub mod ui;

use crate::ui::theme::parse_cookie_header;
use bdnd::{Bdnd, CancelToken, Result};
use bdnd_core::types::SharePeriod;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use state::{
    ActiveTab, AppEvent, AppState, ConfirmAction, InputAction, Modal, ToastLevel,
    TransferDirection, TransferJob, TransferStatus,
};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
}

/// Launch the interactive TUI rooted at `start_path`.
pub async fn run(client: Bdnd, start_path: String) -> Result<()> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)?;

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        prev_hook(info);
    }));

    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let res = event_loop(&client, &mut terminal, start_path).await;

    restore_terminal();
    let _ = terminal.show_cursor();
    res
}

async fn event_loop(
    client: &Bdnd,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    start_path: String,
) -> Result<()> {
    let (app_tx, mut app_rx) = mpsc::unbounded_channel::<AppEvent>();
    let (term_tx, mut term_rx) = mpsc::unbounded_channel::<Event>();
    let stop_reader = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop_reader);

    // Dedicated OS thread for crossterm input polling so async runtime never blocks.
    std::thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            if let Ok(true) = event::poll(Duration::from_millis(50)) {
                match event::read() {
                    Ok(ev) => {
                        if term_tx.send(ev).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    });

    let mut app = AppState::new(start_path);

    if client.session().await.is_some() {
        app.busy_count += 1;
        actions::spawn_account_refresh(client.clone(), app_tx.clone());
        actions::spawn_load_dir(
            client.clone(),
            app.current_path.clone(),
            app.sort_order,
            app.sort_desc,
            app_tx.clone(),
        );
    } else {
        open_qr_login(client, &mut app, &app_tx);
    }

    let mut ticker = tokio::time::interval(Duration::from_millis(100));

    while app.running {
        app.prune_toast();
        terminal.draw(|f| ui::draw(f, &mut app))?;

        tokio::select! {
            biased;
            _ = tokio::signal::ctrl_c() => {
                cancel_active_modals(&app);
                app.running = false;
            }
            Some(term_ev) = term_rx.recv() => match term_ev {
                Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                    handle_key(client, &mut app, key, &app_tx);
                }
                Event::Mouse(mouse) => {
                    handle_mouse(client, &mut app, mouse, &app_tx);
                }
                _ => {}
            },
            Some(ev) = app_rx.recv() => {
                let maybe_refresh = match &ev {
                    AppEvent::OpFinished { refresh, .. } => *refresh,
                    _ => None,
                };
                app.apply_event(ev);
                if let Some(tab) = maybe_refresh {
                    refresh_tab(client, &mut app, tab, &app_tx);
                }
            }
            _ = ticker.tick() => {
                app.tick = app.tick.wrapping_add(1);
            }
        }
    }

    stop_reader.store(true, Ordering::Relaxed);
    cancel_active_modals(&app);
    Ok(())
}

fn cancel_active_modals(app: &AppState) {
    if let Modal::QrLogin { cancel, .. } = &app.modal {
        cancel.cancel();
    }
}

fn is_ctrl_c(key: &KeyEvent) -> bool {
    (key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c' | 'C')))
        || key.code == KeyCode::Char('\x03')
}

fn open_qr_login(client: &Bdnd, app: &mut AppState, tx: &mpsc::UnboundedSender<AppEvent>) {
    let cancel = CancelToken::new();
    app.modal = Modal::QrLogin {
        status: "Requesting QR code…".into(),
        qr: None,
        img_url: String::new(),
        cancel: cancel.clone(),
    };
    actions::spawn_qr_login(client.clone(), cancel, tx.clone());
}

fn refresh_tab(
    client: &Bdnd,
    app: &mut AppState,
    tab: ActiveTab,
    tx: &mpsc::UnboundedSender<AppEvent>,
) {
    if app.account.is_none() && client_unauthenticated_hint(tab) {
        return;
    }
    match tab {
        ActiveTab::Files => {
            app.busy_count += 1;
            actions::spawn_load_dir(
                client.clone(),
                app.current_path.clone(),
                app.sort_order,
                app.sort_desc,
                tx.clone(),
            );
        }
        ActiveTab::Transfers => {}
        ActiveTab::Shares => {
            app.busy_count += 1;
            actions::spawn_load_shares(client.clone(), tx.clone());
        }
        ActiveTab::Recycle => {
            app.busy_count += 1;
            actions::spawn_load_recycle(client.clone(), tx.clone());
        }
        ActiveTab::CloudDl => {
            app.busy_count += 1;
            actions::spawn_load_cloud_dl(client.clone(), tx.clone());
        }
        ActiveTab::Tickets => {
            app.busy_count += 1;
            actions::spawn_load_tickets(client.clone(), tx.clone());
        }
    }
}

fn client_unauthenticated_hint(tab: ActiveTab) -> bool {
    !matches!(tab, ActiveTab::Transfers)
}

fn switch_tab(
    client: &Bdnd,
    app: &mut AppState,
    tab: ActiveTab,
    tx: &mpsc::UnboundedSender<AppEvent>,
) {
    app.active_tab = tab;
    let needs_load = match tab {
        ActiveTab::Shares => !app.shares_loaded,
        ActiveTab::Recycle => !app.recycle_loaded,
        ActiveTab::CloudDl => !app.cloud_dl_loaded,
        ActiveTab::Tickets => !app.tickets_loaded,
        ActiveTab::Files | ActiveTab::Transfers => false,
    };
    if needs_load {
        refresh_tab(client, app, tab, tx);
    }
}

fn handle_mouse(
    client: &Bdnd,
    app: &mut AppState,
    mouse: MouseEvent,
    tx: &mpsc::UnboundedSender<AppEvent>,
) {
    if !matches!(app.modal, Modal::None) {
        return;
    }
    match mouse.kind {
        MouseEventKind::ScrollUp => app.move_selection(-3),
        MouseEventKind::ScrollDown => app.move_selection(3),
        MouseEventKind::Down(MouseButton::Left) => {
            for (idx, rect) in app.tab_areas.clone().into_iter().enumerate() {
                if mouse.column >= rect.x
                    && mouse.column < rect.right()
                    && mouse.row >= rect.y
                    && mouse.row < rect.bottom()
                {
                    switch_tab(client, app, ActiveTab::from_index(idx), tx);
                    return;
                }
            }
            let area = app.main_table_area;
            if mouse.column >= area.x
                && mouse.column < area.right()
                && mouse.row > area.y // skip table header row
                && mouse.row < area.bottom()
            {
                let clicked = (mouse.row - area.y - 1) as usize;
                app.select_index(clicked);
            }
        }
        _ => {}
    }
}

fn handle_key(
    client: &Bdnd,
    app: &mut AppState,
    key: KeyEvent,
    tx: &mpsc::UnboundedSender<AppEvent>,
) {
    if is_ctrl_c(&key) {
        cancel_active_modals(app);
        app.running = false;
        return;
    }

    if !matches!(app.modal, Modal::None) {
        handle_modal_key(client, app, key, tx);
        return;
    }

    // Global shortcuts
    match key.code {
        KeyCode::Char('q') => {
            app.running = false;
            return;
        }
        KeyCode::Char('?') | KeyCode::F(1) => {
            app.modal = Modal::Help;
            return;
        }
        KeyCode::Char('L') => {
            open_qr_login(client, app, tx);
            return;
        }
        KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.modal = Modal::CookieLogin {
                field: 0,
                raw_or_bduss: String::new(),
                stoken: String::new(),
                error: None,
            };
            return;
        }
        KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            actions::spawn_account_refresh(client.clone(), tx.clone());
            refresh_tab(client, app, app.active_tab, tx);
            return;
        }
        KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.move_selection(10);
            return;
        }
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.move_selection(-10);
            return;
        }
        KeyCode::Tab => {
            switch_tab(client, app, app.active_tab.next(), tx);
            return;
        }
        KeyCode::BackTab => {
            switch_tab(client, app, app.active_tab.prev(), tx);
            return;
        }
        KeyCode::Char('1') => {
            switch_tab(client, app, ActiveTab::Files, tx);
            return;
        }
        KeyCode::Char('2') => {
            switch_tab(client, app, ActiveTab::Transfers, tx);
            return;
        }
        KeyCode::Char('3') => {
            switch_tab(client, app, ActiveTab::Shares, tx);
            return;
        }
        KeyCode::Char('4') => {
            switch_tab(client, app, ActiveTab::Recycle, tx);
            return;
        }
        KeyCode::Char('5') => {
            switch_tab(client, app, ActiveTab::CloudDl, tx);
            return;
        }
        KeyCode::Char('6') => {
            switch_tab(client, app, ActiveTab::Tickets, tx);
            return;
        }
        KeyCode::Char('R') | KeyCode::F(5) => {
            refresh_tab(client, app, app.active_tab, tx);
            return;
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.move_selection(1);
            return;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.move_selection(-1);
            return;
        }
        KeyCode::PageDown => {
            app.move_selection(12);
            return;
        }
        KeyCode::PageUp => {
            app.move_selection(-12);
            return;
        }
        KeyCode::Char('g') | KeyCode::Home => {
            app.select_index(0);
            return;
        }
        KeyCode::Char('G') | KeyCode::End => {
            let last = app.active_list_len().saturating_sub(1);
            app.select_index(last);
            return;
        }
        KeyCode::Esc => {
            if !app.filter.is_empty() {
                app.filter.clear();
            } else if app.search_label.is_some() {
                refresh_tab(client, app, ActiveTab::Files, tx);
            }
            return;
        }
        _ => {}
    }

    // Tab-specific shortcuts
    match app.active_tab {
        ActiveTab::Files => handle_files_key(client, app, key, tx),
        ActiveTab::Transfers => {
            if key.code == KeyCode::Char('c')
                && let Some(idx) = app.transfers_table.selected()
                && let Some(job) = app.transfers.get(idx)
            {
                job.cancel.cancel();
                app.set_toast(ToastLevel::Warn, format!("Cancelling {}", job.remote_path));
            } else if key.code == KeyCode::Char('u') {
                app.modal = Modal::Input {
                    title: "Upload Local File".into(),
                    prompt: format!("Enter local path to upload into {}:", app.current_path),
                    value: String::new(),
                    action: InputAction::Upload,
                };
            }
        }
        ActiveTab::Shares => match key.code {
            KeyCode::Char('i') => {
                app.modal = Modal::Input {
                    title: "Inspect Share Link".into(),
                    prompt: "Paste pan.baidu.com/s/... link or slug:".into(),
                    value: String::new(),
                    action: InputAction::ShareInspect,
                };
            }
            KeyCode::Char('o') => {
                if let Some(idx) = app.shares_table.selected()
                    && let Some(item) = app.shares.get(idx)
                    && let Some(link) = item
                        .get("shortlink")
                        .or_else(|| item.get("link"))
                        .and_then(|v| v.as_str())
                    && !link.is_empty()
                {
                    let _ = open::that(link);
                    app.set_toast(ToastLevel::Info, format!("Opened {link}"));
                }
            }
            KeyCode::Char('x') => {
                if let Some(idx) = app.shares_table.selected()
                    && let Some(item) = app.shares.get(idx)
                    && let Some(sid) = item
                        .get("shareId")
                        .or_else(|| item.get("shareid"))
                        .and_then(|v| v.as_u64())
                {
                    app.modal = Modal::Confirm {
                        title: "Cancel Share".into(),
                        message: format!("Cancel share {sid}?"),
                        action: ConfirmAction::CancelShares(vec![sid]),
                    };
                }
            }
            _ => {}
        },
        ActiveTab::Recycle => match key.code {
            KeyCode::Enter => {
                if let Some(idx) = app.recycle_table.selected()
                    && let Some(item) = app.recycle.get(idx)
                    && let Some(fid) = item.get("fs_id").and_then(|v| v.as_u64())
                {
                    app.busy_count += 1;
                    actions::spawn_recycle_restore(client.clone(), vec![fid], tx.clone());
                }
            }
            KeyCode::Char('x') => {
                if let Some(idx) = app.recycle_table.selected()
                    && let Some(item) = app.recycle.get(idx)
                    && let Some(fid) = item.get("fs_id").and_then(|v| v.as_u64())
                {
                    app.modal = Modal::Confirm {
                        title: "Permanent Delete".into(),
                        message: format!("Permanently delete fs_id {fid}?"),
                        action: ConfirmAction::RecycleDelete(vec![fid]),
                    };
                }
            }
            KeyCode::Char('X') => {
                app.modal = Modal::Confirm {
                    title: "Empty Recycle Bin".into(),
                    message: "Permanently delete ALL items in the recycle bin?".into(),
                    action: ConfirmAction::RecycleClear,
                };
            }
            _ => {}
        },
        ActiveTab::CloudDl => match key.code {
            KeyCode::Char('n') => {
                app.modal = Modal::Input {
                    title: "Add Offline Download".into(),
                    prompt: format!(
                        "Enter HTTP/Magnet/ED2K URL (saves to {}):",
                        app.current_path
                    ),
                    value: String::new(),
                    action: InputAction::CloudDlAdd,
                };
            }
            KeyCode::Char('c') => {
                if let Some(idx) = app.cloud_dl_table.selected()
                    && let Some(item) = app.cloud_dl.get(idx)
                    && let Some(tid) = item
                        .get("task_id")
                        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
                {
                    app.busy_count += 1;
                    actions::spawn_cloud_dl_cancel(client.clone(), tid, tx.clone());
                }
            }
            KeyCode::Char('x') => {
                if let Some(idx) = app.cloud_dl_table.selected()
                    && let Some(item) = app.cloud_dl.get(idx)
                    && let Some(tid) = item
                        .get("task_id")
                        .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
                {
                    app.busy_count += 1;
                    actions::spawn_cloud_dl_delete(client.clone(), tid, tx.clone());
                }
            }
            KeyCode::Char('X') => {
                app.modal = Modal::Confirm {
                    title: "Clear Offline Downloads".into(),
                    message: "Clear all offline download tasks?".into(),
                    action: ConfirmAction::CloudDlClear,
                };
            }
            _ => {}
        },
        ActiveTab::Tickets => {
            if key.code == KeyCode::Enter
                && let Some(idx) = app.tickets_table.selected()
                && let Some(item) = app.tickets.get(idx)
                && let Some(id) = item.get("priviledge_id").and_then(|v| v.as_str())
            {
                app.busy_count += 1;
                actions::spawn_ticket_consume(client.clone(), id.to_owned(), tx.clone());
            }
        }
    }
}

fn handle_files_key(
    client: &Bdnd,
    app: &mut AppState,
    key: KeyEvent,
    tx: &mpsc::UnboundedSender<AppEvent>,
) {
    match key.code {
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
            if let Some(f) = app.current_file()
                && f.isdir == 1
            {
                let next = f.path.clone();
                app.busy_count += 1;
                app.filter.clear();
                actions::spawn_load_dir(
                    client.clone(),
                    next,
                    app.sort_order,
                    app.sort_desc,
                    tx.clone(),
                );
            }
        }
        KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Left => {
            if app.search_label.is_some() {
                refresh_tab(client, app, ActiveTab::Files, tx);
            } else {
                let parent = app.parent_path();
                if parent != app.current_path {
                    app.busy_count += 1;
                    app.filter.clear();
                    actions::spawn_load_dir(
                        client.clone(),
                        parent,
                        app.sort_order,
                        app.sort_desc,
                        tx.clone(),
                    );
                }
            }
        }
        KeyCode::Char('~') => {
            if app.current_path != "/" || app.search_label.is_some() {
                app.current_path = "/".to_owned();
                app.filter.clear();
                app.busy_count += 1;
                actions::spawn_load_dir(
                    client.clone(),
                    "/".to_owned(),
                    app.sort_order,
                    app.sort_desc,
                    tx.clone(),
                );
            }
        }
        KeyCode::Char(' ') => {
            if let Some(fid) = app.current_file().map(|f| f.fs_id) {
                if !app.selected_fs_ids.remove(&fid) {
                    app.selected_fs_ids.insert(fid);
                }
                app.move_selection(1);
            }
        }
        KeyCode::Char('a') => {
            if app.selected_fs_ids.len() == app.files.len() && !app.files.is_empty() {
                app.selected_fs_ids.clear();
            } else {
                app.selected_fs_ids = app.files.iter().map(|f| f.fs_id).collect();
            }
        }
        KeyCode::Char('s') => {
            app.cycle_sort();
            refresh_tab(client, app, ActiveTab::Files, tx);
        }
        KeyCode::Char('/') => {
            app.modal = Modal::Input {
                title: "Filter Current Directory".into(),
                prompt: "Substring filter (empty to clear):".into(),
                value: app.filter.clone(),
                action: InputAction::Filter,
            };
        }
        KeyCode::Char('f') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.modal = Modal::Input {
                title: "Remote Search".into(),
                prompt: format!("Search keyword under {}:", app.current_path),
                value: String::new(),
                action: InputAction::RemoteSearch,
            };
        }
        KeyCode::Char('n') => {
            app.modal = Modal::Input {
                title: "New Folder".into(),
                prompt: format!("Folder name inside {}:", app.current_path),
                value: String::new(),
                action: InputAction::Mkdir,
            };
        }
        KeyCode::Char('r') => {
            if let Some(f) = app.current_file() {
                let name = if f.server_filename.is_empty() {
                    f.path.rsplit('/').next().unwrap_or("").to_owned()
                } else {
                    f.server_filename.clone()
                };
                app.modal = Modal::Input {
                    title: "Rename".into(),
                    prompt: format!("New name for {name}:"),
                    value: name,
                    action: InputAction::Rename {
                        path: f.path.clone(),
                    },
                };
            }
        }
        KeyCode::Char('x') | KeyCode::Delete => {
            let items = app.selected_or_current_files();
            if !items.is_empty() {
                let paths: Vec<String> = items.into_iter().map(|f| f.path).collect();
                app.modal = Modal::Confirm {
                    title: "Move to Recycle Bin".into(),
                    message: format!("Move {} item(s) to the recycle bin?", paths.len()),
                    action: ConfirmAction::DeleteFiles(paths),
                };
            }
        }
        KeyCode::Char('d') => {
            if let Some(f) = app.current_file()
                && f.isdir == 0
            {
                let name = if f.server_filename.is_empty() {
                    f.path
                        .rsplit('/')
                        .next()
                        .unwrap_or("download.bin")
                        .to_owned()
                } else {
                    f.server_filename.clone()
                };
                app.modal = Modal::Input {
                    title: "Download File".into(),
                    prompt: format!("Save {} to local path:", f.path),
                    value: format!("./{name}"),
                    action: InputAction::Download {
                        remote_path: f.path.clone(),
                    },
                };
            }
        }
        KeyCode::Char('u') => {
            app.modal = Modal::Input {
                title: "Upload Local File".into(),
                prompt: format!("Local file path to upload to {}:", app.current_path),
                value: String::new(),
                action: InputAction::Upload,
            };
        }
        KeyCode::Char('S') => {
            let items = app.selected_or_current_files();
            if !items.is_empty() {
                app.modal = Modal::ShareCreate {
                    fs_ids: items.into_iter().map(|f| f.fs_id).collect(),
                    pwd: String::new(),
                    period_idx: 1,
                };
            }
        }
        _ => {}
    }
}

fn handle_modal_key(
    client: &Bdnd,
    app: &mut AppState,
    key: KeyEvent,
    tx: &mpsc::UnboundedSender<AppEvent>,
) {
    let modal = std::mem::replace(&mut app.modal, Modal::None);
    match modal {
        Modal::None => {}
        Modal::Help => {
            if !matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Enter | KeyCode::Char('q')
            ) {
                app.modal = Modal::Help;
            }
        }
        Modal::QrLogin {
            status,
            qr,
            img_url,
            cancel,
        } => match key.code {
            KeyCode::Esc => cancel.cancel(),
            KeyCode::Char('q') => {
                cancel.cancel();
                app.running = false;
            }
            KeyCode::Char('r') => {
                cancel.cancel();
                open_qr_login(client, app, tx);
            }
            KeyCode::Char('o') => {
                if !img_url.is_empty() {
                    let _ = open::that(&img_url);
                }
                app.modal = Modal::QrLogin {
                    status,
                    qr,
                    img_url,
                    cancel,
                };
            }
            KeyCode::Char('k') => {
                cancel.cancel();
                app.modal = Modal::CookieLogin {
                    field: 0,
                    raw_or_bduss: String::new(),
                    stoken: String::new(),
                    error: None,
                };
            }
            _ => {
                app.modal = Modal::QrLogin {
                    status,
                    qr,
                    img_url,
                    cancel,
                };
            }
        },
        Modal::CookieLogin {
            mut field,
            mut raw_or_bduss,
            mut stoken,
            mut error,
        } => match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down | KeyCode::Up => {
                field = usize::from(field == 0);
                app.modal = Modal::CookieLogin {
                    field,
                    raw_or_bduss,
                    stoken,
                    error,
                };
            }
            KeyCode::Backspace => {
                if field == 0 {
                    raw_or_bduss.pop();
                } else {
                    stoken.pop();
                }
                app.modal = Modal::CookieLogin {
                    field,
                    raw_or_bduss,
                    stoken,
                    error,
                };
            }
            KeyCode::Char(c) => {
                if field == 0 {
                    raw_or_bduss.push(c);
                } else {
                    stoken.push(c);
                }
                app.modal = Modal::CookieLogin {
                    field,
                    raw_or_bduss,
                    stoken,
                    error,
                };
            }
            KeyCode::Enter => {
                let (b, s) = if stoken.trim().is_empty() && raw_or_bduss.contains('=') {
                    let (pb, ps, _) = parse_cookie_header(&raw_or_bduss);
                    (pb, ps)
                } else {
                    (
                        Some(raw_or_bduss.trim().to_owned()),
                        Some(stoken.trim().to_owned()),
                    )
                };
                match (b, s) {
                    (Some(bd), Some(st)) if !bd.is_empty() && !st.is_empty() => {
                        actions::spawn_cookie_login(client.clone(), bd, st, tx.clone());
                        app.modal = Modal::CookieLogin {
                            field,
                            raw_or_bduss,
                            stoken,
                            error: Some("Signing in…".into()),
                        };
                    }
                    _ => {
                        error = Some("Both BDUSS and STOKEN are required.".into());
                        app.modal = Modal::CookieLogin {
                            field,
                            raw_or_bduss,
                            stoken,
                            error,
                        };
                    }
                }
            }
            _ => {
                app.modal = Modal::CookieLogin {
                    field,
                    raw_or_bduss,
                    stoken,
                    error,
                };
            }
        },
        Modal::Input {
            title,
            prompt,
            mut value,
            action,
        } => match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                value.pop();
                app.modal = Modal::Input {
                    title,
                    prompt,
                    value,
                    action,
                };
            }
            KeyCode::Char(c) => {
                value.push(c);
                app.modal = Modal::Input {
                    title,
                    prompt,
                    value,
                    action,
                };
            }
            KeyCode::Enter => {
                let trimmed = value.trim().to_owned();
                match action {
                    InputAction::Filter => {
                        app.filter = trimmed;
                        app.files_table.select(if app.visible_files().is_empty() {
                            None
                        } else {
                            Some(0)
                        });
                    }
                    InputAction::RemoteSearch if !trimmed.is_empty() => {
                        app.busy_count += 1;
                        actions::spawn_search(
                            client.clone(),
                            trimmed,
                            app.current_path.clone(),
                            tx.clone(),
                        );
                    }
                    InputAction::Mkdir if !trimmed.is_empty() => {
                        let full = join_remote(&app.current_path, &trimmed);
                        app.busy_count += 1;
                        actions::spawn_mkdir(client.clone(), full, tx.clone());
                    }
                    InputAction::Rename { path } if !trimmed.is_empty() => {
                        app.busy_count += 1;
                        actions::spawn_rename(client.clone(), path, trimmed, tx.clone());
                    }
                    InputAction::Download { remote_path } if !trimmed.is_empty() => {
                        let id = app.next_job_id;
                        app.next_job_id += 1;
                        let cancel = CancelToken::new();
                        let local = PathBuf::from(&trimmed);
                        app.transfers.push(TransferJob {
                            id,
                            direction: TransferDirection::Download,
                            remote_path: remote_path.clone(),
                            local_path: trimmed,
                            status: TransferStatus::Queued,
                            bytes_done: 0,
                            total_bytes: 0,
                            encrypted: false,
                            rapid: false,
                            cancel: cancel.clone(),
                        });
                        app.transfers_table.select(Some(app.transfers.len() - 1));
                        app.set_toast(ToastLevel::Info, format!("Queued download {remote_path}"));
                        actions::spawn_download(
                            client.clone(),
                            id,
                            remote_path,
                            local,
                            cancel,
                            tx.clone(),
                        );
                    }
                    InputAction::Upload if !trimmed.is_empty() => {
                        let local = PathBuf::from(&trimmed);
                        let name = local
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "upload.bin".into());
                        let remote_path = join_remote(&app.current_path, &name);
                        let id = app.next_job_id;
                        app.next_job_id += 1;
                        let cancel = CancelToken::new();
                        app.transfers.push(TransferJob {
                            id,
                            direction: TransferDirection::Upload,
                            remote_path: remote_path.clone(),
                            local_path: trimmed,
                            status: TransferStatus::Queued,
                            bytes_done: 0,
                            total_bytes: 0,
                            encrypted: false,
                            rapid: false,
                            cancel: cancel.clone(),
                        });
                        app.transfers_table.select(Some(app.transfers.len() - 1));
                        app.set_toast(ToastLevel::Info, format!("Queued upload {remote_path}"));
                        actions::spawn_upload(
                            client.clone(),
                            id,
                            local,
                            remote_path,
                            cancel,
                            tx.clone(),
                        );
                    }
                    InputAction::CloudDlAdd if !trimmed.is_empty() => {
                        app.busy_count += 1;
                        actions::spawn_cloud_dl_add(
                            client.clone(),
                            trimmed,
                            app.current_path.clone(),
                            tx.clone(),
                        );
                    }
                    InputAction::ShareInspect if !trimmed.is_empty() => {
                        app.busy_count += 1;
                        actions::spawn_share_inspect(client.clone(), trimmed, tx.clone());
                    }
                    _ => {}
                }
            }
            _ => {
                app.modal = Modal::Input {
                    title,
                    prompt,
                    value,
                    action,
                };
            }
        },
        Modal::ShareCreate {
            fs_ids,
            mut pwd,
            mut period_idx,
        } => match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab => {
                period_idx = (period_idx + 1) % 4;
                app.modal = Modal::ShareCreate {
                    fs_ids,
                    pwd,
                    period_idx,
                };
            }
            KeyCode::Backspace => {
                pwd.pop();
                app.modal = Modal::ShareCreate {
                    fs_ids,
                    pwd,
                    period_idx,
                };
            }
            KeyCode::Char(c) if pwd.len() < 4 => {
                pwd.push(c);
                app.modal = Modal::ShareCreate {
                    fs_ids,
                    pwd,
                    period_idx,
                };
            }
            KeyCode::Enter => {
                let period = match period_idx % 4 {
                    0 => SharePeriod::OneDay,
                    1 => SharePeriod::SevenDays,
                    2 => SharePeriod::ThirtyDays,
                    _ => SharePeriod::Permanent,
                };
                app.busy_count += 1;
                actions::spawn_share_create(client.clone(), fs_ids, pwd, period, tx.clone());
            }
            _ => {
                app.modal = Modal::ShareCreate {
                    fs_ids,
                    pwd,
                    period_idx,
                };
            }
        },
        Modal::Confirm {
            title,
            message,
            action,
        } => match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                app.busy_count += 1;
                match action {
                    ConfirmAction::DeleteFiles(paths) => {
                        actions::spawn_delete(client.clone(), paths, tx.clone());
                    }
                    ConfirmAction::CancelShares(ids) => {
                        actions::spawn_share_cancel(client.clone(), ids, tx.clone());
                    }
                    ConfirmAction::RecycleDelete(ids) => {
                        actions::spawn_recycle_delete(client.clone(), ids, tx.clone());
                    }
                    ConfirmAction::RecycleClear => {
                        actions::spawn_recycle_clear(client.clone(), tx.clone());
                    }
                    ConfirmAction::CloudDlClear => {
                        actions::spawn_cloud_dl_clear(client.clone(), tx.clone());
                    }
                }
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
            _ => {
                app.modal = Modal::Confirm {
                    title,
                    message,
                    action,
                };
            }
        },
    }
}

fn join_remote(dir: &str, name: &str) -> String {
    if name.starts_with('/') {
        return name.to_owned();
    }
    let trimmed = dir.trim_end_matches('/');
    if trimmed.is_empty() {
        format!("/{name}")
    } else {
        format!("{trimmed}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_client() -> Bdnd {
        Bdnd::builder().build().unwrap()
    }

    #[tokio::test]
    async fn test_qr_modal_ctrl_c_and_shortcuts() {
        let client = test_client();
        let (tx, _rx) = mpsc::unbounded_channel();

        for key in [
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Char('C'), KeyModifiers::CONTROL),
            KeyEvent::new(KeyCode::Char('\x03'), KeyModifiers::NONE),
        ] {
            let mut app = AppState::new("/".into());
            let cancel = CancelToken::new();
            app.modal = Modal::QrLogin {
                status: "Waiting".into(),
                qr: None,
                img_url: String::new(),
                cancel: cancel.clone(),
            };
            handle_key(&client, &mut app, key, &tx);
            assert!(cancel.is_cancelled(), "Ctrl-C must cancel QR poll");
            assert!(!app.running, "Ctrl-C must stop TUI loop");
        }

        let mut app = AppState::new("/".into());
        let cancel_q = CancelToken::new();
        app.modal = Modal::QrLogin {
            status: "Waiting".into(),
            qr: None,
            img_url: String::new(),
            cancel: cancel_q.clone(),
        };
        handle_key(
            &client,
            &mut app,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
            &tx,
        );
        assert!(cancel_q.is_cancelled());
        assert!(!app.running);

        let mut app = AppState::new("/".into());
        let cancel_esc = CancelToken::new();
        app.modal = Modal::QrLogin {
            status: "Waiting".into(),
            qr: None,
            img_url: String::new(),
            cancel: cancel_esc.clone(),
        };
        handle_key(
            &client,
            &mut app,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            &tx,
        );
        assert!(cancel_esc.is_cancelled());
        assert!(app.running);
        assert!(matches!(app.modal, Modal::None));
    }

    #[tokio::test]
    async fn test_tui_extra_shortcuts() {
        let client = test_client();
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = AppState::new("/sub/dir".into());
        for i in 0..15 {
            app.files.push(bdnd_core::api::fs::FileMeta {
                fs_id: i,
                path: format!("/sub/dir/f{i}.txt"),
                server_filename: format!("f{i}.txt"),
                size: 10,
                isdir: 0,
                category: 6,
                md5: None,
                server_ctime: None,
                server_mtime: None,
                local_ctime: None,
                local_mtime: None,
                dlink: None,
                thumbs: None,
                block_list: None,
            });
        }
        app.files_table.select(Some(0));

        // Ctrl+D jumps down 10 rows; Ctrl+U jumps back up 10 rows.
        handle_key(
            &client,
            &mut app,
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL),
            &tx,
        );
        assert_eq!(app.files_table.selected(), Some(10));
        handle_key(
            &client,
            &mut app,
            KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
            &tx,
        );
        assert_eq!(app.files_table.selected(), Some(0));

        // F1 opens Help modal.
        handle_key(
            &client,
            &mut app,
            KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE),
            &tx,
        );
        assert!(matches!(app.modal, Modal::Help));
        app.modal = Modal::None;

        // `~` jumps to root `/`.
        handle_key(
            &client,
            &mut app,
            KeyEvent::new(KeyCode::Char('~'), KeyModifiers::NONE),
            &tx,
        );
        assert_eq!(app.current_path, "/");
    }
}
