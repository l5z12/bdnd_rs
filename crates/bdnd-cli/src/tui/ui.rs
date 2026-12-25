//! Pure Ratatui 0.30 rendering logic for the interactive `bdnd` TUI.

use crate::tui::state::{
    ActiveTab, AppState, Modal, ToastLevel, TransferDirection, TransferStatus,
};
use crate::ui::theme::{format_bytes, format_timestamp};
use bdnd_core::types::VipType;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, HorizontalAlignment, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Clear, Gauge, LineGauge, Paragraph, Row, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Table, Tabs, Wrap,
};

const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

const BG_ACCENT: Color = Color::Cyan;
const FG_MUTED: Color = Color::DarkGray;
const FG_DIR: Color = Color::Cyan;
const FG_OK: Color = Color::Green;
const FG_WARN: Color = Color::Yellow;
const FG_ERR: Color = Color::Red;

/// Render the entire TUI frame (pure and directly testable with `TestBackend`).
pub fn draw(frame: &mut Frame, app: &mut AppState) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header + tab bar
            Constraint::Min(8),    // active workspace
            Constraint::Length(1), // footer / toast
        ])
        .split(area);

    draw_header(frame, app, chunks[0]);
    match app.active_tab {
        ActiveTab::Files => draw_files_tab(frame, app, chunks[1]),
        ActiveTab::Transfers => draw_transfers_tab(frame, app, chunks[1]),
        ActiveTab::Shares => draw_shares_tab(frame, app, chunks[1]),
        ActiveTab::Recycle => draw_recycle_tab(frame, app, chunks[1]),
        ActiveTab::CloudDl => draw_cloud_dl_tab(frame, app, chunks[1]),
        ActiveTab::Tickets => draw_tickets_tab(frame, app, chunks[1]),
    }
    draw_footer(frame, app, chunks[2]);
    draw_modal(frame, app, area);
}

fn draw_header(frame: &mut Frame, app: &mut AppState, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(2)])
        .split(area);

    // Top identity & quota line
    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(28), Constraint::Length(34)])
        .split(rows[0]);

    let spin = if app.busy_count > 0 {
        format!(" {} ", SPINNER[app.tick % SPINNER.len()])
    } else {
        " ".to_owned()
    };
    let mut left_spans = vec![
        Span::styled(
            " BDND ",
            Style::new()
                .fg(Color::Black)
                .bg(BG_ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(spin, Style::new().fg(BG_ACCENT)),
    ];
    if let Some(ref acc) = app.account {
        let (vip_label, vip_color) = match acc.vip {
            VipType::Svip => (format!("SVIP Lv.{}", acc.vip_level), Color::Yellow),
            VipType::Vip => (format!("VIP Lv.{}", acc.vip_level), Color::Magenta),
            VipType::Normal => ("Free".to_owned(), FG_MUTED),
        };
        left_spans.push(Span::styled(
            acc.name.clone(),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        ));
        left_spans.push(Span::raw("  "));
        left_spans.push(Span::styled(
            vip_label,
            Style::new().fg(vip_color).add_modifier(Modifier::BOLD),
        ));
    } else {
        left_spans.push(Span::styled(
            "Not signed in  (press L for QR login)",
            Style::new().fg(FG_WARN),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(left_spans)), top_cols[0]);

    if let Some((used, total)) = app.quota {
        let ratio = if total == 0 {
            0.0
        } else {
            (used as f64 / total as f64).clamp(0.0, 1.0)
        };
        let label = format!("{} / {}", format_bytes(used), format_bytes(total));
        let gauge_color = if ratio >= 0.90 {
            FG_ERR
        } else if ratio >= 0.75 {
            FG_WARN
        } else {
            BG_ACCENT
        };
        let gauge = LineGauge::default()
            .filled_style(Style::new().fg(gauge_color))
            .unfilled_style(Style::new().fg(FG_MUTED))
            .label(Span::styled(label, Style::new().fg(Color::White)))
            .ratio(ratio);
        frame.render_widget(gauge, top_cols[1]);
    }

    // Tab bar
    let titles: Vec<Line> = ActiveTab::ALL
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let label = match t {
                ActiveTab::Transfers if !app.transfers.is_empty() => {
                    format!(" {} {} ({}) ", i + 1, t.title(), app.transfers.len())
                }
                _ => format!(" {} {} ", i + 1, t.title()),
            };
            Line::from(label)
        })
        .collect();
    let tabs = Tabs::new(titles)
        .select(app.active_tab.index())
        .style(Style::new().fg(FG_MUTED))
        .highlight_style(
            Style::new()
                .fg(Color::Black)
                .bg(BG_ACCENT)
                .add_modifier(Modifier::BOLD),
        )
        .divider(Span::styled("│", Style::new().fg(FG_MUTED)))
        .block(
            Block::default()
                .borders(ratatui::widgets::Borders::BOTTOM)
                .border_style(Style::new().fg(FG_MUTED)),
        );
    frame.render_widget(tabs, rows[1]);

    // Store clickable tab hitboxes (approximate equal widths along top bar).
    app.tab_areas.clear();
    let mut x = rows[1].x;
    for t in ActiveTab::ALL {
        let w = (t.title().len() + 6) as u16;
        let w = w.min(rows[1].right().saturating_sub(x));
        app.tab_areas.push(Rect::new(x, rows[1].y, w, 1));
        x = x.saturating_add(w + 1);
    }
}

fn draw_files_tab(frame: &mut Frame, app: &mut AppState, area: Rect) {
    let show_inspector = area.width >= 92;
    let body = if show_inspector {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(100)])
            .split(area)
    };

    let visible: Vec<_> = app.visible_files().into_iter().cloned().collect();
    let title = if let Some(ref kw) = app.search_label {
        format!(" Search: \"{kw}\" ({}) ", visible.len())
    } else {
        let sel = app.selected_fs_ids.len();
        if sel > 0 {
            format!(" {}  [{} selected] ", app.current_path, sel)
        } else {
            format!(" {} ", app.current_path)
        }
    };
    let sort_arrow = if app.sort_desc { "↓" } else { "↑" };
    let sort_tag = format!(" sort: {}{sort_arrow} ", app.sort_order.as_str());
    let filter_tag = if app.filter.is_empty() {
        String::new()
    } else {
        format!(" filter: {} ", app.filter)
    };

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BG_ACCENT))
        .title(Line::from(Span::styled(
            title,
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )))
        .title(
            Line::from(vec![
                Span::styled(filter_tag, Style::new().fg(FG_WARN)),
                Span::styled(sort_tag, Style::new().fg(FG_MUTED)),
            ])
            .right_aligned(),
        );

    let inner = block.inner(body[0]);
    app.main_table_area = inner;

    if visible.is_empty() {
        let msg = if app.account.is_none() {
            "Press L to sign in with QR code, or Ctrl+K for Cookie login."
        } else if !app.filter.is_empty() {
            "No entries match the current filter. Press Esc to clear."
        } else {
            "Directory is empty."
        };
        let p = Paragraph::new(Line::from(Span::styled(msg, Style::new().fg(FG_MUTED))))
            .alignment(HorizontalAlignment::Center)
            .block(block);
        frame.render_widget(p, body[0]);
    } else {
        let rows: Vec<Row> = visible
            .iter()
            .map(|f| {
                let checked = app.selected_fs_ids.contains(&f.fs_id);
                let mark = if checked { "✓" } else { " " };
                let (icon, name_style) = if f.isdir == 1 {
                    ("DIR ", Style::new().fg(FG_DIR).add_modifier(Modifier::BOLD))
                } else {
                    ("FILE", Style::new().fg(Color::White))
                };
                let name = if f.server_filename.is_empty() {
                    &f.path
                } else {
                    &f.server_filename
                };
                let size = if f.isdir == 1 {
                    "-".to_owned()
                } else {
                    format_bytes(f.size)
                };
                let modified = f
                    .server_mtime
                    .map(format_timestamp)
                    .unwrap_or_else(|| "-".into());
                Row::new(vec![
                    Span::styled(
                        format!("{mark} {icon}"),
                        if checked {
                            Style::new().fg(FG_OK).add_modifier(Modifier::BOLD)
                        } else if f.isdir == 1 {
                            Style::new().fg(FG_DIR)
                        } else {
                            Style::new().fg(FG_MUTED)
                        },
                    ),
                    Span::styled(
                        if f.isdir == 1 {
                            format!("{name}/")
                        } else {
                            name.clone()
                        },
                        name_style,
                    ),
                    Span::styled(size, Style::new().fg(Color::White)),
                    Span::styled(modified, Style::new().fg(FG_MUTED)),
                ])
            })
            .collect();

        let header = Row::new(["TYPE", "NAME", "SIZE", "MODIFIED"])
            .style(Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD))
            .bottom_margin(0);

        let table = Table::new(
            rows,
            [
                Constraint::Length(7),
                Constraint::Min(18),
                Constraint::Length(12),
                Constraint::Length(17),
            ],
        )
        .header(header)
        .row_highlight_style(
            Style::new()
                .bg(Color::DarkGray)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("❯ ")
        .block(block);

        frame.render_stateful_widget(table, body[0], &mut app.files_table);

        let mut sb_state =
            ScrollbarState::new(visible.len()).position(app.files_table.selected().unwrap_or(0));
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight),
            inner,
            &mut sb_state,
        );
    }

    if show_inspector {
        let insp_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(FG_MUTED))
            .title(Line::from(Span::styled(
                " Inspector ",
                Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
            )));
        let lines = if let Some(f) = app.current_file() {
            let mut l = vec![
                Line::from(Span::styled(
                    if f.server_filename.is_empty() {
                        f.path.clone()
                    } else {
                        f.server_filename.clone()
                    },
                    Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                kv_line("Path", &f.path),
                kv_line("Type", if f.isdir == 1 { "Directory" } else { "File" }),
                kv_line("Size", &format!("{} ({} B)", format_bytes(f.size), f.size)),
                kv_line("FS ID", &f.fs_id.to_string()),
            ];
            if let Some(ts) = f.server_mtime {
                l.push(kv_line("Modified", &format_timestamp(ts)));
            }
            if let Some(md5) = f.decoded_md5() {
                l.push(kv_line("MD5", &md5));
            }
            l.push(Line::from(""));
            l.push(Line::from(Span::styled(
                "Quick actions",
                Style::new().fg(FG_MUTED).add_modifier(Modifier::BOLD),
            )));
            l.push(Line::from("  Enter open  d download  u upload"));
            l.push(Line::from("  n mkdir   r rename    x delete"));
            l.push(Line::from("  S share   Space select  ? help"));
            l
        } else {
            vec![Line::from(Span::styled(
                "Select a file or folder to inspect.",
                Style::new().fg(FG_MUTED),
            ))]
        };
        let p = Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(insp_block);
        frame.render_widget(p, body[1]);
    }
}

fn kv_line(k: &str, v: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{k:<9} "), Style::new().fg(FG_MUTED)),
        Span::styled(v.to_owned(), Style::new().fg(Color::White)),
    ])
}

fn draw_transfers_tab(frame: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BG_ACCENT))
        .title(Line::from(Span::styled(
            format!(" Transfers ({}) ", app.transfers.len()),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )))
        .title(
            Line::from(Span::styled(
                " c cancel selected  u upload ",
                Style::new().fg(FG_MUTED),
            ))
            .right_aligned(),
        );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if app.transfers.is_empty() {
        let p = Paragraph::new(Line::from(Span::styled(
            "No transfers yet. Press `d` on a file to download or `u` to upload.",
            Style::new().fg(FG_MUTED),
        )))
        .alignment(HorizontalAlignment::Center);
        frame.render_widget(p, inner);
        return;
    }

    let card_h = 3u16;
    let max_cards = (inner.height / card_h).max(1) as usize;
    let selected = app.transfers_table.selected().unwrap_or(0);
    let offset = selected.saturating_sub(max_cards.saturating_sub(1));
    for (slot, (idx, job)) in app
        .transfers
        .iter()
        .enumerate()
        .skip(offset)
        .take(max_cards)
        .enumerate()
    {
        let rect = Rect::new(
            inner.x,
            inner.y + (slot as u16) * card_h,
            inner.width,
            card_h.min(
                inner
                    .bottom()
                    .saturating_sub(inner.y + (slot as u16) * card_h),
            ),
        );
        let (dir_label, arrow) = match job.direction {
            TransferDirection::Upload => ("UP", "←"),
            TransferDirection::Download => ("DN", "→"),
        };
        let (st_label, bar_color) = match &job.status {
            TransferStatus::Queued => ("queued".to_owned(), FG_MUTED),
            TransferStatus::Running(s) => (s.clone(), BG_ACCENT),
            TransferStatus::Completed => ("done".to_owned(), FG_OK),
            TransferStatus::Failed(e) => (format!("failed: {e}"), FG_ERR),
            TransferStatus::Cancelled => ("cancelled".to_owned(), FG_WARN),
        };
        let mut tags = String::new();
        if job.encrypted {
            tags.push_str(" [ENC]");
        }
        if job.rapid {
            tags.push_str(" [RAPID]");
        }
        let ratio = if job.total_bytes > 0 {
            (job.bytes_done as f64 / job.total_bytes as f64).clamp(0.0, 1.0)
        } else if matches!(job.status, TransferStatus::Completed) {
            1.0
        } else {
            0.0
        };
        let title = format!(
            " [{dir_label}] {} {arrow} {}{tags} - {st_label} ",
            job.remote_path, job.local_path
        );
        let border_color = if idx == selected { BG_ACCENT } else { FG_MUTED };
        let g = Gauge::default()
            .block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(border_color))
                    .title(Line::from(title)),
            )
            .gauge_style(Style::new().fg(bar_color).bg(Color::Black))
            .ratio(ratio)
            .label(format!(
                "{} / {} ({:.0}%)",
                format_bytes(job.bytes_done),
                format_bytes(job.total_bytes),
                ratio * 100.0
            ));
        frame.render_widget(g, rect);
    }
}

fn draw_shares_tab(frame: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BG_ACCENT))
        .title(Line::from(Span::styled(
            format!(" Shares ({}) ", app.shares.len()),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )))
        .title(
            Line::from(Span::styled(
                " i inspect  o open  x cancel  R refresh ",
                Style::new().fg(FG_MUTED),
            ))
            .right_aligned(),
        );
    app.main_table_area = block.inner(area);
    if app.shares.is_empty() {
        let p = Paragraph::new(Line::from(Span::styled(
            "No active shares loaded. Press R to refresh or i to inspect a share link.",
            Style::new().fg(FG_MUTED),
        )))
        .alignment(HorizontalAlignment::Center)
        .block(block);
        frame.render_widget(p, area);
        return;
    }
    let rows: Vec<Row> = app
        .shares
        .iter()
        .map(|s| {
            let sid = s
                .get("shareId")
                .or_else(|| s.get("shareid"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                .to_string();
            let link = s
                .get("shortlink")
                .or_else(|| s.get("link"))
                .and_then(|v| v.as_str())
                .unwrap_or("-")
                .to_owned();
            let pwd = s
                .get("passwd")
                .or_else(|| s.get("pwd"))
                .and_then(|v| v.as_str())
                .filter(|x| !x.is_empty())
                .unwrap_or("-")
                .to_owned();
            let views = s
                .get("vCnt")
                .or_else(|| s.get("vcnt"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                .to_string();
            let ctime = s
                .get("ctime")
                .and_then(|v| v.as_u64())
                .map(format_timestamp)
                .unwrap_or_else(|| "-".into());
            Row::new(vec![sid, link, pwd, views, ctime])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(14),
            Constraint::Min(24),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(17),
        ],
    )
    .header(
        Row::new(["SHARE ID", "LINK", "PWD", "VIEWS", "CREATED"])
            .style(Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD)),
    )
    .row_highlight_style(
        Style::new()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("❯ ")
    .block(block);
    frame.render_stateful_widget(table, area, &mut app.shares_table);
}

fn draw_recycle_tab(frame: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BG_ACCENT))
        .title(Line::from(Span::styled(
            format!(" Recycle Bin ({}) ", app.recycle.len()),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )))
        .title(
            Line::from(Span::styled(
                " Enter restore  x delete  X empty  R refresh ",
                Style::new().fg(FG_MUTED),
            ))
            .right_aligned(),
        );
    app.main_table_area = block.inner(area);
    if app.recycle.is_empty() {
        let p = Paragraph::new(Line::from(Span::styled(
            "Recycle bin is empty. Press R to refresh.",
            Style::new().fg(FG_MUTED),
        )))
        .alignment(HorizontalAlignment::Center)
        .block(block);
        frame.render_widget(p, area);
        return;
    }
    let rows: Vec<Row> = app
        .recycle
        .iter()
        .map(|item| {
            let path = item
                .get("path")
                .or_else(|| item.get("server_filename"))
                .and_then(|v| v.as_str())
                .unwrap_or("-")
                .to_owned();
            let size = format_bytes(item.get("size").and_then(|v| v.as_u64()).unwrap_or(0));
            let del = item
                .get("delete_time")
                .and_then(|v| v.as_u64())
                .map(format_timestamp)
                .unwrap_or_else(|| "-".into());
            let left = item
                .get("leftTime")
                .and_then(|v| v.as_i64())
                .map(|d| format!("{d}d"))
                .unwrap_or_else(|| "-".into());
            Row::new(vec![path, size, del, left])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Min(24),
            Constraint::Length(12),
            Constraint::Length(17),
            Constraint::Length(8),
        ],
    )
    .header(
        Row::new(["PATH", "SIZE", "DELETED", "LEFT"])
            .style(Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD)),
    )
    .row_highlight_style(
        Style::new()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("❯ ")
    .block(block);
    frame.render_stateful_widget(table, area, &mut app.recycle_table);
}

fn draw_cloud_dl_tab(frame: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BG_ACCENT))
        .title(Line::from(Span::styled(
            format!(" Cloud Offline Downloads ({}) ", app.cloud_dl.len()),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )))
        .title(
            Line::from(Span::styled(
                " n add URL  c cancel  x delete  X clear  R refresh ",
                Style::new().fg(FG_MUTED),
            ))
            .right_aligned(),
        );
    app.main_table_area = block.inner(area);
    if app.cloud_dl.is_empty() {
        let p = Paragraph::new(Line::from(Span::styled(
            "No offline download tasks. Press n to add a URL or R to refresh.",
            Style::new().fg(FG_MUTED),
        )))
        .alignment(HorizontalAlignment::Center)
        .block(block);
        frame.render_widget(p, area);
        return;
    }
    let rows: Vec<Row> = app
        .cloud_dl
        .iter()
        .map(|t| {
            let id = t
                .get("task_id")
                .and_then(|v| {
                    v.as_u64()
                        .map(|n| n.to_string())
                        .or_else(|| v.as_str().map(ToOwned::to_owned))
                })
                .unwrap_or_else(|| "-".into());
            let name = t
                .get("task_name")
                .or_else(|| t.get("save_path"))
                .and_then(|v| v.as_str())
                .unwrap_or("-")
                .to_owned();
            let st = t
                .get("status")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse().ok())
                        .or_else(|| v.as_i64())
                })
                .unwrap_or(-1);
            let status = match st {
                0 => "finished",
                1 => "downloading",
                8 => "cancelled",
                _ => "error",
            }
            .to_owned();
            let total = t
                .get("file_size")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse().ok())
                        .or_else(|| v.as_u64())
                })
                .unwrap_or(0);
            let done = t
                .get("finished_size")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse().ok())
                        .or_else(|| v.as_u64())
                })
                .unwrap_or(0);
            let pct = if total > 0 {
                format!("{:.0}%", (done as f64 / total as f64) * 100.0)
            } else {
                "-".into()
            };
            Row::new(vec![id, name, status, format_bytes(total), pct])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Min(22),
            Constraint::Length(13),
            Constraint::Length(12),
            Constraint::Length(8),
        ],
    )
    .header(
        Row::new(["TASK ID", "NAME", "STATUS", "SIZE", "DONE"])
            .style(Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD)),
    )
    .row_highlight_style(
        Style::new()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("❯ ")
    .block(block);
    frame.render_stateful_widget(table, area, &mut app.cloud_dl_table);
}

fn draw_tickets_tab(frame: &mut Frame, app: &mut AppState, area: Rect) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BG_ACCENT))
        .title(Line::from(Span::styled(
            format!(" Acceleration Tickets ({}) ", app.tickets.len()),
            Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
        )))
        .title(
            Line::from(Span::styled(
                " Enter redeem  R refresh ",
                Style::new().fg(FG_MUTED),
            ))
            .right_aligned(),
        );
    app.main_table_area = block.inner(area);
    if app.tickets.is_empty() {
        let p = Paragraph::new(Line::from(Span::styled(
            "No acceleration tickets available. Press R to refresh.",
            Style::new().fg(FG_MUTED),
        )))
        .alignment(HorizontalAlignment::Center)
        .block(block);
        frame.render_widget(p, area);
        return;
    }
    let rows: Vec<Row> = app
        .tickets
        .iter()
        .map(|t| {
            let id = t
                .get("priviledge_id")
                .and_then(|v| v.as_str())
                .unwrap_or("-")
                .to_owned();
            let title = t
                .get("title")
                .or_else(|| t.get("desc"))
                .and_then(|v| v.as_str())
                .unwrap_or("Speedup Ticket")
                .to_owned();
            let dur = t
                .get("duration")
                .and_then(|v| v.as_u64())
                .map(|s| format!("{s}s"))
                .unwrap_or_else(|| "-".into());
            let exp = t
                .get("expired_time")
                .or_else(|| t.get("expire_time"))
                .and_then(|v| v.as_u64())
                .map(format_timestamp)
                .unwrap_or_else(|| "-".into());
            Row::new(vec![id, title, dur, exp])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(18),
            Constraint::Min(20),
            Constraint::Length(10),
            Constraint::Length(17),
        ],
    )
    .header(
        Row::new(["ID", "TITLE", "DURATION", "EXPIRES"])
            .style(Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD)),
    )
    .row_highlight_style(
        Style::new()
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("❯ ")
    .block(block);
    frame.render_stateful_widget(table, area, &mut app.tickets_table);
}

fn draw_footer(frame: &mut Frame, app: &AppState, area: Rect) {
    if let Some(ref toast) = app.toast {
        let (badge, color) = match toast.level {
            ToastLevel::Success => (" OK ", FG_OK),
            ToastLevel::Info => (" INFO ", BG_ACCENT),
            ToastLevel::Warn => (" WARN ", FG_WARN),
            ToastLevel::Error => (" ERR ", FG_ERR),
        };
        let line = Line::from(vec![
            Span::styled(
                badge,
                Style::new()
                    .fg(Color::Black)
                    .bg(color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(toast.message.clone(), Style::new().fg(color)),
        ]);
        frame.render_widget(Paragraph::new(line), area);
        return;
    }

    let keys = [
        ("Tab/1-6", "tabs"),
        ("j/k", "move"),
        ("Enter", "open"),
        ("/", "filter"),
        ("d", "dl"),
        ("u", "ul"),
        ("L", "login"),
        ("?", "help"),
        ("q", "quit"),
    ];
    let mut spans = Vec::new();
    for (i, (k, desc)) in keys.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(
            *k,
            Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {desc}"), Style::new().fg(FG_MUTED)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width.saturating_sub(2));
    let h = height.min(area.height.saturating_sub(2));
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

fn draw_modal(frame: &mut Frame, app: &AppState, area: Rect) {
    match &app.modal {
        Modal::None => {}
        Modal::Help => {
            let popup = centered_rect(64, 20, area);
            frame.render_widget(Clear, popup);
            let text = vec![
                Line::from(Span::styled(
                    "Navigation",
                    Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD),
                )),
                Line::from("  1-6 / Tab / Shift+Tab  Switch workspace tabs"),
                Line::from("  j/k or ↑/↓             Move selection (Ctrl+D/U, PgUp/Dn, g/G)"),
                Line::from("  Enter / l              Open directory (or redeem/restore)"),
                Line::from("  Backspace / h  /  ~    Parent dir / clear search / jump to /"),
                Line::from(""),
                Line::from(Span::styled(
                    "Files & Transfers",
                    Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD),
                )),
                Line::from("  Space / a              Toggle selection / select all"),
                Line::from("  /  /  Ctrl+F           Inline filter / remote search"),
                Line::from("  s  /  R, F5, Ctrl+R    Cycle sort / refresh (tab or all)"),
                Line::from("  d  /  u                Download / upload file"),
                Line::from("  n  /  r  /  x  /  S    Mkdir / rename / delete / share"),
                Line::from("  o (Shares tab)         Open selected share link in browser"),
                Line::from(""),
                Line::from(Span::styled(
                    "Account & General",
                    Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD),
                )),
                Line::from("  L  /  Ctrl+K           QR login / Cookie login"),
                Line::from("  ?, F1  /  Esc  /  q    Toggle help / close modal / quit"),
            ];
            let p = Paragraph::new(text).block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(BG_ACCENT))
                    .title(Line::from(Span::styled(
                        " Keybindings ",
                        Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                    )))
                    .title_bottom(Line::from(" Press Esc or ? to close ").centered()),
            );
            frame.render_widget(p, popup);
        }
        Modal::QrLogin {
            status,
            qr,
            img_url,
            ..
        } => {
            let (qr_lines, qr_w) = match qr {
                Some(mat) => {
                    let lines = mat.to_ratatui_lines(2);
                    (lines, (mat.width + 4) as u16)
                }
                None => (vec![Line::from("Generating QR code…")], 36),
            };
            let w = qr_w.saturating_add(6).max(48);
            let h = (qr_lines.len() as u16).saturating_add(8);
            let popup = centered_rect(w, h, area);
            frame.render_widget(Clear, popup);

            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(BG_ACCENT))
                .title(Line::from(Span::styled(
                    " Sign in - Scan QR Code ",
                    Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                )))
                .title_bottom(
                    Line::from(" k cookie · r refresh · o open · Esc dismiss · q / Ctrl-C quit ")
                        .centered(),
                );
            let inner = block.inner(popup);
            frame.render_widget(block, popup);

            let mut lines = Vec::with_capacity(qr_lines.len() + 4);
            lines.push(Line::from(""));
            for l in qr_lines {
                lines.push(l.centered());
            }
            lines.push(Line::from(""));
            lines.push(
                Line::from(Span::styled(
                    format!("{} {status}", SPINNER[app.tick % SPINNER.len()]),
                    Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD),
                ))
                .centered(),
            );
            if !img_url.is_empty() && inner.height > (lines.len() as u16) {
                lines.push(
                    Line::from(Span::styled(img_url.clone(), Style::new().fg(FG_MUTED))).centered(),
                );
            }
            frame.render_widget(Paragraph::new(lines), inner);
        }
        Modal::CookieLogin {
            field,
            raw_or_bduss,
            stoken,
            error,
        } => {
            let popup = centered_rect(64, 13, area);
            frame.render_widget(Clear, popup);
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(BG_ACCENT))
                .title(Line::from(Span::styled(
                    " Cookie Login ",
                    Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                )))
                .title_bottom(
                    Line::from(" Tab switch field · Enter submit · Esc cancel ").centered(),
                );
            let inner = block.inner(popup).inner(Margin::new(1, 0));
            frame.render_widget(block, popup);

            let masked = |s: &str| -> String {
                if s.is_empty() {
                    String::new()
                } else {
                    "•".repeat(s.chars().count().min(44))
                }
            };
            let f0_style = if *field == 0 {
                Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(FG_MUTED)
            };
            let f1_style = if *field == 1 {
                Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(FG_MUTED)
            };
            let mut lines = vec![
                Line::from(Span::styled(
                    "Paste full Cookie header OR enter BDUSS + STOKEN:",
                    Style::new().fg(FG_MUTED),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    format!(
                        "{} BDUSS (or Cookie header):",
                        if *field == 0 { "❯" } else { " " }
                    ),
                    f0_style,
                )),
                Line::from(format!("  {}", masked(raw_or_bduss))),
                Line::from(""),
                Line::from(Span::styled(
                    format!(
                        "{} Netdisk STOKEN (optional if pasted header):",
                        if *field == 1 { "❯" } else { " " }
                    ),
                    f1_style,
                )),
                Line::from(format!("  {}", masked(stoken))),
            ];
            if let Some(err) = error {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    err.clone(),
                    Style::new().fg(FG_ERR),
                )));
            }
            frame.render_widget(Paragraph::new(lines), inner);
        }
        Modal::Input {
            title,
            prompt,
            value,
            ..
        } => {
            let popup = centered_rect(60, 7, area);
            frame.render_widget(Clear, popup);
            let lines = vec![
                Line::from(Span::styled(prompt.clone(), Style::new().fg(FG_MUTED))),
                Line::from(""),
                Line::from(vec![
                    Span::styled("❯ ", Style::new().fg(BG_ACCENT)),
                    Span::styled(value.clone(), Style::new().fg(Color::White)),
                    Span::styled("▌", Style::new().fg(BG_ACCENT)),
                ]),
            ];
            let p = Paragraph::new(lines).block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(BG_ACCENT))
                    .title(Line::from(Span::styled(
                        format!(" {title} "),
                        Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                    )))
                    .title_bottom(Line::from(" Enter confirm · Esc cancel ").centered()),
            );
            frame.render_widget(p, popup);
        }
        Modal::ShareCreate {
            fs_ids,
            pwd,
            period_idx,
        } => {
            const PERIODS: [&str; 4] = ["1 day", "7 days", "30 days", "Permanent"];
            let popup = centered_rect(54, 10, area);
            frame.render_widget(Clear, popup);
            let lines = vec![
                Line::from(format!("Sharing {} item(s)", fs_ids.len())),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Passcode (empty = public): ", Style::new().fg(FG_MUTED)),
                    Span::styled(pwd.clone(), Style::new().fg(Color::White)),
                    Span::styled("▌", Style::new().fg(BG_ACCENT)),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Expiration (Tab): ", Style::new().fg(FG_MUTED)),
                    Span::styled(
                        PERIODS[*period_idx % PERIODS.len()],
                        Style::new().fg(BG_ACCENT).add_modifier(Modifier::BOLD),
                    ),
                ]),
            ];
            let p = Paragraph::new(lines).block(
                Block::bordered()
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(BG_ACCENT))
                    .title(Line::from(Span::styled(
                        " Create Share Link ",
                        Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
                    )))
                    .title_bottom(
                        Line::from(" Tab period · Enter create · Esc cancel ").centered(),
                    ),
            );
            frame.render_widget(p, popup);
        }
        Modal::Confirm { title, message, .. } => {
            let popup = centered_rect(54, 7, area);
            frame.render_widget(Clear, popup);
            let p = Paragraph::new(vec![Line::from(""), Line::from(message.clone()).centered()])
                .wrap(Wrap { trim: false })
                .block(
                    Block::bordered()
                        .border_type(BorderType::Rounded)
                        .border_style(Style::new().fg(FG_WARN))
                        .title(Line::from(Span::styled(
                            format!(" {title} "),
                            Style::new().fg(FG_WARN).add_modifier(Modifier::BOLD),
                        )))
                        .title_bottom(Line::from(" y confirm · n / Esc cancel ").centered()),
                );
            frame.render_widget(p, popup);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::draw;
    use crate::tui::state::{
        AccountSummary, ActiveTab, AppState, Modal, TransferDirection, TransferJob, TransferStatus,
    };
    use crate::ui::qr::QrMatrix;
    use bdnd::CancelToken;
    use bdnd_core::api::fs::FileMeta;
    use bdnd_core::types::VipType;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn render_text(app: &mut AppState, w: u16, h: u16) -> String {
        let backend = TestBackend::new(w, h);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| draw(f, app)).unwrap();
        let buf = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..h {
            for x in 0..w {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    #[test]
    fn test_tui_renders_all_tabs_and_responsive_widths() {
        let mut app = AppState::new("/".into());
        app.account = Some(AccountSummary {
            uk: 12345,
            name: "alice".into(),
            vip: VipType::Svip,
            vip_level: 5,
        });
        app.quota = Some((2048, 4096));
        app.files.push(FileMeta {
            fs_id: 1,
            path: "/Docs".into(),
            server_filename: "Docs".into(),
            size: 0,
            isdir: 1,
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
        app.transfers.push(TransferJob {
            id: 1,
            direction: TransferDirection::Download,
            remote_path: "/movie.mp4".into(),
            local_path: "./movie.mp4".into(),
            status: TransferStatus::Running("Downloading".into()),
            bytes_done: 50,
            total_bytes: 100,
            encrypted: true,
            rapid: false,
            cancel: CancelToken::new(),
        });

        let wide = render_text(&mut app, 130, 36);
        assert!(wide.contains("BDND"));
        assert!(wide.contains("alice"));
        assert!(wide.contains("Inspector"));
        assert!(wide.contains("Docs"));

        let narrow = render_text(&mut app, 75, 24);
        assert!(narrow.contains("BDND"));
        assert!(!narrow.contains("Inspector"));

        for tab in ActiveTab::ALL {
            app.active_tab = tab;
            let text = render_text(&mut app, 100, 30);
            assert!(text.contains(tab.title()));
        }
    }

    #[test]
    fn test_tui_renders_qr_login_and_help_modals() {
        let mut app = AppState::new("/".into());
        let qr = QrMatrix::from_text("https://passport.baidu.com/v2/qrcode/tui-test").unwrap();
        app.modal = Modal::QrLogin {
            status: "Waiting for scan…".into(),
            qr: Some(qr),
            img_url: "https://passport.baidu.com/v2/qrcode/tui-test".into(),
            cancel: CancelToken::new(),
        };
        let qr_screen = render_text(&mut app, 120, 40);
        assert!(qr_screen.contains("Scan QR Code"));
        assert!(qr_screen.contains("Waiting for scan"));
        assert!(qr_screen.contains('█') || qr_screen.contains('▀') || qr_screen.contains('▄'));

        app.modal = Modal::Help;
        let help_screen = render_text(&mut app, 100, 30);
        assert!(help_screen.contains("Keybindings"));
        assert!(help_screen.contains("Ctrl+K"));
    }
}
