//! Application state, events, and modal models for the interactive `bdnd` TUI.

use crate::ui::qr::QrMatrix;
use bdnd::{CancelToken, TransferEvent};
use bdnd_core::api::fs::FileMeta;
use bdnd_core::types::{SortOrder, VipType};
use ratatui::layout::Rect;
use ratatui::widgets::TableState;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// Top-level workspace tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Files,
    Transfers,
    Shares,
    Recycle,
    CloudDl,
    Tickets,
}

impl ActiveTab {
    pub const ALL: [Self; 6] = [
        Self::Files,
        Self::Transfers,
        Self::Shares,
        Self::Recycle,
        Self::CloudDl,
        Self::Tickets,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Transfers => "Transfers",
            Self::Shares => "Shares",
            Self::Recycle => "Recycle",
            Self::CloudDl => "Cloud DL",
            Self::Tickets => "Tickets",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Files => 0,
            Self::Transfers => 1,
            Self::Shares => 2,
            Self::Recycle => 3,
            Self::CloudDl => 4,
            Self::Tickets => 5,
        }
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL[idx % Self::ALL.len()]
    }

    pub fn next(self) -> Self {
        Self::from_index(self.index() + 1)
    }

    pub fn prev(self) -> Self {
        Self::from_index((self.index() + Self::ALL.len() - 1) % Self::ALL.len())
    }
}

/// Toast severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warn,
    Error,
}

/// Transient status notification displayed along the bottom border.
#[derive(Debug, Clone)]
pub struct Toast {
    pub level: ToastLevel,
    pub message: String,
    pub expires_at: Instant,
}

/// Cached account metadata for the header bar.
#[derive(Debug, Clone)]
pub struct AccountSummary {
    pub uk: u64,
    pub name: String,
    pub vip: VipType,
    pub vip_level: u32,
}

/// Direction of an in-flight or completed transfer job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferDirection {
    Upload,
    Download,
}

/// Lifecycle state of a queued transfer job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferStatus {
    Queued,
    Running(String),
    Completed,
    Failed(String),
    Cancelled,
}

/// Live transfer job row rendered in the `Transfers` tab.
#[derive(Debug, Clone)]
pub struct TransferJob {
    pub id: u64,
    pub direction: TransferDirection,
    pub remote_path: String,
    pub local_path: String,
    pub status: TransferStatus,
    pub bytes_done: u64,
    pub total_bytes: u64,
    pub encrypted: bool,
    pub rapid: bool,
    pub cancel: CancelToken,
}

/// Follow-up action triggered when a text input modal is submitted.
#[derive(Debug, Clone)]
pub enum InputAction {
    Filter,
    RemoteSearch,
    Mkdir,
    Rename { path: String },
    Download { remote_path: String },
    Upload,
    CloudDlAdd,
    ShareInspect,
}

/// Follow-up action triggered when a confirmation modal is accepted.
#[derive(Debug, Clone)]
pub enum ConfirmAction {
    DeleteFiles(Vec<String>),
    CancelShares(Vec<u64>),
    RecycleDelete(Vec<u64>),
    RecycleClear,
    CloudDlClear,
}

/// Active modal overlay rendered above the workspace.
#[derive(Debug, Clone)]
pub enum Modal {
    None,
    Help,
    QrLogin {
        status: String,
        qr: Option<QrMatrix>,
        img_url: String,
        cancel: CancelToken,
    },
    CookieLogin {
        field: usize,
        raw_or_bduss: String,
        stoken: String,
        error: Option<String>,
    },
    Input {
        title: String,
        prompt: String,
        value: String,
        action: InputAction,
    },
    ShareCreate {
        fs_ids: Vec<u64>,
        pwd: String,
        period_idx: usize,
    },
    Confirm {
        title: String,
        message: String,
        action: ConfirmAction,
    },
}

/// Background task events routed back into the TUI event loop.
#[derive(Debug)]
pub enum AppEvent {
    AccountLoaded(AccountSummary),
    QuotaLoaded {
        used: u64,
        total: u64,
    },
    DirLoaded {
        path: String,
        entries: Vec<FileMeta>,
        is_search: bool,
        search_keyword: Option<String>,
    },
    SharesLoaded(Vec<serde_json::Value>),
    RecycleLoaded(Vec<serde_json::Value>),
    CloudDlLoaded(Vec<serde_json::Value>),
    TicketsLoaded(Vec<serde_json::Value>),
    QrReady {
        qr: Option<QrMatrix>,
        img_url: String,
        status: String,
    },
    QrStatus(String),
    LoginSucceeded(AccountSummary),
    LoginFailed(String),
    TransferUpdate {
        id: u64,
        event: TransferEvent,
    },
    TransferFinished {
        id: u64,
        result: std::result::Result<String, String>,
    },
    OpFinished {
        toast: (ToastLevel, String),
        refresh: Option<ActiveTab>,
    },
    Error(String),
}

/// Full TUI state container.
pub struct AppState {
    pub active_tab: ActiveTab,
    pub running: bool,
    pub tick: usize,
    pub busy_count: usize,
    pub account: Option<AccountSummary>,
    pub quota: Option<(u64, u64)>,

    // Files tab
    pub current_path: String,
    pub search_label: Option<String>,
    pub files: Vec<FileMeta>,
    pub files_table: TableState,
    pub selected_fs_ids: BTreeSet<u64>,
    pub sort_order: SortOrder,
    pub sort_desc: bool,
    pub filter: String,

    // Transfers tab
    pub transfers: Vec<TransferJob>,
    pub transfers_table: TableState,
    pub next_job_id: u64,

    // Secondary tabs
    pub shares: Vec<serde_json::Value>,
    pub shares_loaded: bool,
    pub shares_table: TableState,

    pub recycle: Vec<serde_json::Value>,
    pub recycle_loaded: bool,
    pub recycle_table: TableState,

    pub cloud_dl: Vec<serde_json::Value>,
    pub cloud_dl_loaded: bool,
    pub cloud_dl_table: TableState,

    pub tickets: Vec<serde_json::Value>,
    pub tickets_loaded: bool,
    pub tickets_table: TableState,

    // Layout hitboxes for mouse interaction
    pub tab_areas: Vec<Rect>,
    pub main_table_area: Rect,

    // Overlays & notifications
    pub modal: Modal,
    pub toast: Option<Toast>,
}

impl AppState {
    pub fn new(start_path: String) -> Self {
        let mut files_table = TableState::default();
        files_table.select(Some(0));
        Self {
            active_tab: ActiveTab::Files,
            running: true,
            tick: 0,
            busy_count: 0,
            account: None,
            quota: None,
            current_path: if start_path.starts_with('/') {
                start_path
            } else {
                format!("/{start_path}")
            },
            search_label: None,
            files: Vec::new(),
            files_table,
            selected_fs_ids: BTreeSet::new(),
            sort_order: SortOrder::Name,
            sort_desc: false,
            filter: String::new(),
            transfers: Vec::new(),
            transfers_table: TableState::default(),
            next_job_id: 1,
            shares: Vec::new(),
            shares_loaded: false,
            shares_table: TableState::default(),
            recycle: Vec::new(),
            recycle_loaded: false,
            recycle_table: TableState::default(),
            cloud_dl: Vec::new(),
            cloud_dl_loaded: false,
            cloud_dl_table: TableState::default(),
            tickets: Vec::new(),
            tickets_loaded: false,
            tickets_table: TableState::default(),
            tab_areas: Vec::new(),
            main_table_area: Rect::default(),
            modal: Modal::None,
            toast: None,
        }
    }

    pub fn set_toast(&mut self, level: ToastLevel, message: impl Into<String>) {
        self.toast = Some(Toast {
            level,
            message: message.into(),
            expires_at: Instant::now() + Duration::from_secs(5),
        });
    }

    pub fn prune_toast(&mut self) {
        if let Some(ref t) = self.toast
            && Instant::now() >= t.expires_at
        {
            self.toast = None;
        }
    }

    /// Files matching the active inline filter substring (case-insensitive).
    pub fn visible_files(&self) -> Vec<&FileMeta> {
        let q = self.filter.trim().to_ascii_lowercase();
        if q.is_empty() {
            self.files.iter().collect()
        } else {
            self.files
                .iter()
                .filter(|f| {
                    let name = if f.server_filename.is_empty() {
                        &f.path
                    } else {
                        &f.server_filename
                    };
                    name.to_ascii_lowercase().contains(&q)
                })
                .collect()
        }
    }

    pub fn current_file(&self) -> Option<&FileMeta> {
        let idx = self.files_table.selected()?;
        self.visible_files().get(idx).copied()
    }

    pub fn selected_or_current_files(&self) -> Vec<FileMeta> {
        if !self.selected_fs_ids.is_empty() {
            return self
                .files
                .iter()
                .filter(|f| self.selected_fs_ids.contains(&f.fs_id))
                .cloned()
                .collect();
        }
        self.current_file().cloned().into_iter().collect()
    }

    pub fn active_list_len(&self) -> usize {
        match self.active_tab {
            ActiveTab::Files => self.visible_files().len(),
            ActiveTab::Transfers => self.transfers.len(),
            ActiveTab::Shares => self.shares.len(),
            ActiveTab::Recycle => self.recycle.len(),
            ActiveTab::CloudDl => self.cloud_dl.len(),
            ActiveTab::Tickets => self.tickets.len(),
        }
    }

    pub fn active_table_state_mut(&mut self) -> &mut TableState {
        match self.active_tab {
            ActiveTab::Files => &mut self.files_table,
            ActiveTab::Transfers => &mut self.transfers_table,
            ActiveTab::Shares => &mut self.shares_table,
            ActiveTab::Recycle => &mut self.recycle_table,
            ActiveTab::CloudDl => &mut self.cloud_dl_table,
            ActiveTab::Tickets => &mut self.tickets_table,
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.active_list_len();
        if len == 0 {
            self.active_table_state_mut().select(None);
            return;
        }
        let state = self.active_table_state_mut();
        let current = state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, len as isize - 1) as usize;
        state.select(Some(next));
    }

    pub fn select_index(&mut self, idx: usize) {
        let len = self.active_list_len();
        if len == 0 {
            self.active_table_state_mut().select(None);
        } else {
            self.active_table_state_mut().select(Some(idx.min(len - 1)));
        }
    }

    pub fn cycle_sort(&mut self) {
        (self.sort_order, self.sort_desc) = match (self.sort_order, self.sort_desc) {
            (SortOrder::Name, false) => (SortOrder::Name, true),
            (SortOrder::Name, true) => (SortOrder::Size, true),
            (SortOrder::Size, true) => (SortOrder::Size, false),
            (SortOrder::Size, false) => (SortOrder::Time, true),
            (SortOrder::Time, true) => (SortOrder::Time, false),
            (SortOrder::Time, false) => (SortOrder::Name, false),
        };
    }

    pub fn parent_path(&self) -> String {
        let trimmed = self.current_path.trim_end_matches('/');
        if trimmed.is_empty() {
            return "/".to_owned();
        }
        match trimmed.rfind('/') {
            Some(0) | None => "/".to_owned(),
            Some(idx) => trimmed[..idx].to_owned(),
        }
    }

    pub fn apply_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::AccountLoaded(acc) => {
                self.account = Some(acc);
            }
            AppEvent::QuotaLoaded { used, total } => {
                self.quota = Some((used, total));
            }
            AppEvent::DirLoaded {
                path,
                entries,
                is_search,
                search_keyword,
            } => {
                self.busy_count = self.busy_count.saturating_sub(1);
                self.current_path = path;
                self.search_label = if is_search { search_keyword } else { None };
                self.files = entries;
                self.selected_fs_ids.clear();
                self.files_table
                    .select(if self.files.is_empty() { None } else { Some(0) });
            }
            AppEvent::SharesLoaded(list) => {
                self.busy_count = self.busy_count.saturating_sub(1);
                self.shares = list;
                self.shares_loaded = true;
                self.shares_table.select(if self.shares.is_empty() {
                    None
                } else {
                    Some(0)
                });
            }
            AppEvent::RecycleLoaded(list) => {
                self.busy_count = self.busy_count.saturating_sub(1);
                self.recycle = list;
                self.recycle_loaded = true;
                self.recycle_table.select(if self.recycle.is_empty() {
                    None
                } else {
                    Some(0)
                });
            }
            AppEvent::CloudDlLoaded(list) => {
                self.busy_count = self.busy_count.saturating_sub(1);
                self.cloud_dl = list;
                self.cloud_dl_loaded = true;
                self.cloud_dl_table.select(if self.cloud_dl.is_empty() {
                    None
                } else {
                    Some(0)
                });
            }
            AppEvent::TicketsLoaded(list) => {
                self.busy_count = self.busy_count.saturating_sub(1);
                self.tickets = list;
                self.tickets_loaded = true;
                self.tickets_table.select(if self.tickets.is_empty() {
                    None
                } else {
                    Some(0)
                });
            }
            AppEvent::QrReady {
                qr,
                img_url,
                status,
            } => {
                if let Modal::QrLogin {
                    qr: ref mut q,
                    img_url: ref mut u,
                    status: ref mut s,
                    ..
                } = self.modal
                {
                    *q = qr;
                    *u = img_url;
                    *s = status;
                }
            }
            AppEvent::QrStatus(text) => {
                if let Modal::QrLogin {
                    status: ref mut s, ..
                } = self.modal
                {
                    *s = text;
                }
            }
            AppEvent::LoginSucceeded(acc) => {
                self.account = Some(acc.clone());
                self.modal = Modal::None;
                self.set_toast(
                    ToastLevel::Success,
                    format!("Logged in as {} (uk={})", acc.name, acc.uk),
                );
            }
            AppEvent::LoginFailed(msg) => match &mut self.modal {
                Modal::CookieLogin { error, .. } => {
                    *error = Some(msg);
                }
                Modal::QrLogin { status, .. } => {
                    *status = format!("Error: {msg}");
                }
                _ => {
                    self.set_toast(ToastLevel::Error, msg);
                }
            },
            AppEvent::TransferUpdate { id, event } => {
                if let Some(job) = self.transfers.iter_mut().find(|j| j.id == id) {
                    match event {
                        TransferEvent::UploadHashing { total_bytes, .. } => {
                            job.total_bytes = total_bytes;
                            job.status = TransferStatus::Running("Hashing".into());
                        }
                        TransferEvent::UploadRapidHit { .. } => {
                            job.rapid = true;
                            job.bytes_done = job.total_bytes;
                            job.status = TransferStatus::Running("Rapid hit".into());
                        }
                        TransferEvent::UploadPrecreated {
                            total_parts,
                            missing_parts,
                            ..
                        } => {
                            job.status = TransferStatus::Running(format!(
                                "Uploading ({missing_parts}/{total_parts} chunks)"
                            ));
                        }
                        TransferEvent::UploadPartDone {
                            bytes_done,
                            total_bytes,
                            ..
                        } => {
                            job.bytes_done = bytes_done;
                            job.total_bytes = total_bytes;
                            job.status = TransferStatus::Running("Uploading".into());
                        }
                        TransferEvent::UploadCompleted {
                            total_bytes, rapid, ..
                        } => {
                            job.bytes_done = total_bytes;
                            job.total_bytes = total_bytes;
                            job.rapid = rapid;
                            job.status = TransferStatus::Completed;
                        }
                        TransferEvent::DownloadLocated {
                            total_bytes,
                            encrypted,
                            ..
                        } => {
                            job.total_bytes = total_bytes;
                            job.encrypted = encrypted;
                            job.status = TransferStatus::Running("Downloading".into());
                        }
                        TransferEvent::DownloadRangeDone {
                            bytes_done,
                            total_bytes,
                            ..
                        } => {
                            job.bytes_done = bytes_done;
                            job.total_bytes = total_bytes;
                            job.status = TransferStatus::Running("Downloading".into());
                        }
                        TransferEvent::DownloadMirrorFallback { .. } => {
                            job.status = TransferStatus::Running("Switching mirror".into());
                        }
                        TransferEvent::DownloadVerifying { .. } => {
                            job.status = TransferStatus::Running("Verifying MD5".into());
                        }
                        TransferEvent::DownloadCompleted { total_bytes, .. } => {
                            job.bytes_done = total_bytes;
                            job.total_bytes = total_bytes;
                            job.status = TransferStatus::Completed;
                        }
                    }
                }
            }
            AppEvent::TransferFinished { id, result } => {
                if let Some(job) = self.transfers.iter_mut().find(|j| j.id == id) {
                    match result {
                        Ok(msg) => {
                            job.status = TransferStatus::Completed;
                            job.bytes_done = job.total_bytes;
                            self.set_toast(ToastLevel::Success, msg);
                        }
                        Err(err) => {
                            if err.contains("cancelled") {
                                job.status = TransferStatus::Cancelled;
                            } else {
                                job.status = TransferStatus::Failed(err.clone());
                            }
                            self.set_toast(ToastLevel::Error, err);
                        }
                    }
                }
            }
            AppEvent::OpFinished { toast, .. } => {
                self.busy_count = self.busy_count.saturating_sub(1);
                self.set_toast(toast.0, toast.1);
            }
            AppEvent::Error(msg) => {
                self.busy_count = self.busy_count.saturating_sub(1);
                self.set_toast(ToastLevel::Error, msg);
            }
        }
    }
}
