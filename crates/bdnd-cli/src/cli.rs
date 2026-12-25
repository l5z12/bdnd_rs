//! `clap` command-line definition for `bdnd`.

use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use std::path::PathBuf;

/// Command-line interface and interactive TUI for Baidu Netdisk built on the `bdnd` SDK.
#[derive(Debug, Parser)]
#[command(
    name = "bdnd",
    version,
    about = "Baidu Netdisk CLI & TUI (v8.11.2.101 desktop protocol)"
)]
pub struct Cli {
    /// Path to TOML config file (default: <config_dir>/bdnd/config.toml).
    #[arg(long, global = true, env = "BDND_CONFIG")]
    pub config: Option<PathBuf>,

    /// Path to session JSON file (default: <config_dir>/bdnd/session.json).
    #[arg(long, global = true, env = "BDND_SESSION")]
    pub session: Option<PathBuf>,

    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    pub json: bool,

    /// Skip confirmation prompts on destructive commands.
    #[arg(short, long, global = true)]
    pub yes: bool,

    /// Disable ANSI colors and decorative styling.
    #[arg(long, global = true, env = "NO_COLOR")]
    pub no_color: bool,

    /// HTTP/HTTPS/SOCKS proxy URL.
    #[arg(long, global = true, env = "BDND_PROXY")]
    pub proxy: Option<String>,

    /// Request timeout in seconds.
    #[arg(long, global = true, env = "BDND_TIMEOUT")]
    pub timeout: Option<u64>,

    /// Maximum retry attempts on transient errors.
    #[arg(long, global = true)]
    pub max_retries: Option<u32>,

    /// Request rate limit (requests per second).
    #[arg(long, global = true)]
    pub rate_limit: Option<f64>,

    /// Transfer bandwidth limit (e.g. `10M`, `512KiB`).
    #[arg(long, global = true)]
    pub bandwidth_limit: Option<String>,

    /// Request transit-encrypted CDN URLs (`0` plaintext, `1` encrypted).
    #[arg(long, global = true)]
    pub eck: Option<u8>,

    /// Desktop OS platform (`windows`, `mac`, `linux`).
    #[arg(long, global = true)]
    pub platform: Option<String>,

    /// Enable verbose debug request tracing (secrets redacted).
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Subcommand to run. Omit in an interactive terminal to launch the full-screen TUI.
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Launch the interactive full-screen terminal UI (default when run with no arguments).
    Tui {
        /// Starting remote directory path.
        #[arg(default_value = "/")]
        path: String,
    },
    /// Interactively configure device identity, client settings, and optional sign-in.
    Init(InitArgs),
    /// Manage authentication and saved session state.
    Auth {
        #[command(subcommand)]
        action: AuthCommand,
    },
    /// Show the currently authenticated account profile.
    #[command(visible_alias = "me")]
    Whoami,
    /// List files and directories inside a remote path.
    Ls {
        #[arg(default_value = "/")]
        path: String,
        #[arg(long, default_value = "name")]
        order: String,
        #[arg(long)]
        desc: bool,
        #[arg(long, default_value_t = 1000)]
        limit: u32,
        #[arg(long)]
        all: bool,
    },
    /// Show metadata for one or more remote paths.
    Stat {
        paths: Vec<String>,
        #[arg(long)]
        dlink: bool,
        #[arg(long)]
        blocks: bool,
        #[arg(long)]
        thumb: bool,
    },
    /// Recursively list remote files as a tree.
    Tree {
        #[arg(default_value = "/")]
        path: String,
        #[arg(long)]
        max_depth: Option<usize>,
    },
    /// Search remote files by keyword.
    #[command(visible_alias = "find")]
    Search {
        keyword: String,
        #[arg(long)]
        dir: Option<String>,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 100)]
        num: u32,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        no_recursive: bool,
    },
    /// Create remote directory (or parent chain with `-p`).
    Mkdir {
        path: String,
        #[arg(short, long)]
        parents: bool,
    },
    /// Copy remote items to a destination directory.
    Cp {
        sources: Vec<String>,
        #[arg(long)]
        dest: String,
        #[arg(long, default_value = "fail")]
        ondup: String,
        #[arg(long)]
        no_wait: bool,
    },
    /// Move remote items to a destination directory.
    Mv {
        sources: Vec<String>,
        #[arg(long)]
        dest: String,
        #[arg(long, default_value = "fail")]
        ondup: String,
        #[arg(long)]
        no_wait: bool,
    },
    /// Rename a remote file or directory in place.
    Rename { path: String, new_name: String },
    /// Move remote items to the recycle bin.
    Rm {
        paths: Vec<String>,
        #[arg(long)]
        no_wait: bool,
    },
    /// Display storage quota usage.
    Quota,
    /// Fetch incremental file-tree delta events (`filediff`).
    Diff {
        #[arg(long)]
        cursor: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        no_blocks: bool,
    },
    /// Upload a local file or directory to Netdisk.
    #[command(visible_alias = "up")]
    Upload {
        local: PathBuf,
        remote: String,
        #[arg(short, long)]
        recursive: bool,
        #[arg(long)]
        no_rapid: bool,
        #[arg(long)]
        no_resume: bool,
        /// Disable `/api/batch/partcommit` recovery for staged chunks when resuming.
        #[arg(long)]
        no_part_commit: bool,
        #[arg(long)]
        concurrency: Option<usize>,
        #[arg(long, default_value = "rename")]
        rtype: String,
    },
    /// Download a remote file to disk.
    #[command(visible_alias = "dl")]
    Download {
        remote: String,
        #[arg(default_value = ".")]
        local: PathBuf,
        #[arg(long)]
        no_resume: bool,
        #[arg(long)]
        no_verify: bool,
        #[arg(long)]
        concurrency: Option<usize>,
        #[arg(long)]
        chunk_size: Option<String>,
        #[arg(long)]
        eck: Option<u8>,
    },
    /// Resolve ranked CDN download URLs (`locatedownload`).
    Locate {
        remote: String,
        #[arg(long)]
        eck: Option<u8>,
    },
    /// Manage share links.
    Share {
        #[command(subcommand)]
        action: ShareCommand,
    },
    /// Manage the recycle bin.
    #[command(visible_alias = "trash")]
    Recycle {
        #[command(subcommand)]
        action: RecycleCommand,
    },
    /// Manage offline download (`cloud_dl`) tasks.
    #[command(visible_alias = "cdl")]
    CloudDl {
        #[command(subcommand)]
        action: CloudDlCommand,
    },
    /// Query and redeem download acceleration tickets.
    Tickets {
        #[command(subcommand)]
        action: TicketsCommand,
    },
    /// Offline protocol and cryptographic utilities.
    Crypto {
        #[command(subcommand)]
        action: CryptoCommand,
    },
    /// View or initialize CLI configuration.
    Config {
        #[command(subcommand)]
        action: ConfigCommand,
    },
    /// Generate shell completion scripts.
    Completions { shell: Shell },
}

#[derive(Debug, Clone, Args)]
pub struct InitArgs {
    /// Overwrite or update an existing `config.toml` without prompting.
    #[arg(long)]
    pub force: bool,
    /// Skip interactive prompts and apply flags + defaults directly.
    #[arg(long)]
    pub non_interactive: bool,
    /// Numeric OS version string (e.g. `10.0.22631`, `14.6.1`, `6.8.0`).
    #[arg(long)]
    pub os_ver: Option<String>,
    /// Installer distribution channel ID.
    #[arg(long)]
    pub channel_id: Option<String>,
    /// 64-bit Windows flag (`true` / `false`).
    #[arg(long)]
    pub win64: Option<bool>,
    /// Override desktop client version string (e.g. `8.11.2.101`).
    #[arg(long)]
    pub app_ver: Option<String>,
    /// Override upload SDK version string (e.g. `1.2.1.212`).
    #[arg(long)]
    pub sdk_ver: Option<String>,
    /// Override P2SP kernel version string (e.g. `3.0.20.234`).
    #[arg(long)]
    pub kernel_ver: Option<String>,
    /// Reuse an existing persisted `devuid` (`BDIMXV2-O_...`).
    #[arg(long)]
    pub devuid: Option<String>,
    /// Derive a deterministic `devuid` from a 32-char uppercase hex `pc_code`.
    #[arg(long)]
    pub pc_code: Option<String>,
    /// CPU serial component used with `--pc-code`.
    #[arg(long, default_value = "0")]
    pub cpu: String,
    /// System drive serial component used with `--pc-code`.
    #[arg(long, default_value = "0")]
    pub disk: String,
    /// Adapter MAC (12 uppercase hex chars) used with `--pc-code`.
    #[arg(long)]
    pub mac: Option<String>,
    /// System volume serial (8 uppercase hex chars) used with `--pc-code`.
    #[arg(long)]
    pub vol: Option<String>,
    /// HTTPS flag for PCS locate requests (`0` or `1`).
    #[arg(long)]
    pub ehps: Option<u8>,
    /// Optional PCS kernel `ndut_fmt` query parameter.
    #[arg(long)]
    pub ndut_fmt: Option<String>,
    /// Concurrent chunk upload workers.
    #[arg(long)]
    pub upload_concurrency: Option<usize>,
    /// Concurrent range download workers.
    #[arg(long)]
    pub download_concurrency: Option<usize>,
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Start interactive QR-code login (renders a scannable QR code in the terminal).
    Login {
        /// Save the QR code PNG image to this path.
        #[arg(long)]
        save_qr: Option<PathBuf>,
        /// Open the QR code PNG in the default OS image viewer.
        #[arg(long)]
        open: bool,
        /// Do not render the QR code in the terminal (print URL only).
        #[arg(long)]
        no_qr: bool,
        /// Timeout in seconds waiting for scan confirmation.
        #[arg(long, default_value_t = 180)]
        timeout: u64,
    },
    /// Bootstrap session from `BDUSS` and Netdisk `STOKEN` cookies (prompts securely if omitted).
    Cookies {
        #[arg(long, env = "BDND_BDUSS")]
        bduss: Option<String>,
        #[arg(long, env = "BDND_STOKEN")]
        stoken: Option<String>,
    },
    /// Exchange `BDUSS` and `ptoken` for Netdisk `STOKEN` and bootstrap session.
    Passport {
        #[arg(long, env = "BDND_BDUSS")]
        bduss: Option<String>,
        #[arg(long, env = "BDND_PTOKEN")]
        ptoken: Option<String>,
    },
    /// Re-bootstrap `uk`, `bdstoken`, `sign_key`, and VIP tier using stored cookies.
    Refresh,
    /// Clear saved session state.
    Logout,
    /// Display current stored session summary (secrets masked).
    Status,
}

#[derive(Debug, Subcommand)]
pub enum ShareCommand {
    /// Create a share link for one or more `fs_id`s.
    Create {
        fs_ids: Vec<u64>,
        #[arg(long, default_value = "")]
        pwd: String,
        #[arg(long, default_value_t = 7)]
        days: u32,
        #[arg(long)]
        public: bool,
    },
    /// Inspect share metadata from a full `pan.baidu.com/s/...` URL or slug.
    Info { link: String },
    /// Verify a share passcode from a URL or slug and print `randsk` (`sekey`).
    Verify {
        link: String,
        /// Passcode (uses `?pwd=` from URL or prompts interactively if omitted).
        pwd: Option<String>,
    },
    /// List files inside a share link (by `--link` or `--shareid`/`--uk`).
    List {
        /// Full share URL or slug (auto-resolves `shareid`/`uk` and optional `pwd`).
        #[arg(long)]
        link: Option<String>,
        /// Optional extraction passcode (used with `--link`).
        #[arg(long)]
        pwd: Option<String>,
        #[arg(long)]
        shareid: Option<u64>,
        #[arg(long)]
        uk: Option<u64>,
        #[arg(long)]
        dir: Option<String>,
        #[arg(long)]
        sekey: Option<String>,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 100)]
        num: u32,
    },
    /// Save shared `fs_id`s into a destination directory (by `--link` or `--shareid`/`--from-uk`).
    Save {
        /// Full share URL or slug (auto-resolves `shareid`/`uk` and optional `pwd`).
        #[arg(long)]
        link: Option<String>,
        /// Optional extraction passcode (used with `--link`).
        #[arg(long)]
        pwd: Option<String>,
        #[arg(long)]
        shareid: Option<u64>,
        #[arg(long)]
        from_uk: Option<u64>,
        #[arg(long)]
        dest: String,
        #[arg(long)]
        sekey: Option<String>,
        #[arg(long)]
        no_wait: bool,
        fs_ids: Vec<u64>,
    },
    /// List active shares created by this account.
    Records {
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 50)]
        num: u32,
    },
    /// Cancel one or more active shares.
    Cancel { share_ids: Vec<u64> },
}

#[derive(Debug, Subcommand)]
pub enum RecycleCommand {
    List {
        #[arg(default_value = "/")]
        dir: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 100)]
        num: u32,
    },
    Search {
        keyword: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 50)]
        num: u32,
    },
    Restore {
        fs_ids: Vec<u64>,
    },
    Delete {
        fs_ids: Vec<u64>,
    },
    Clear,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CloudDlFilter {
    Finished,
    Downloading,
    All,
}

#[derive(Debug, Subcommand)]
pub enum CloudDlCommand {
    Add {
        url: String,
        #[arg(default_value = "/")]
        save_path: String,
    },
    List {
        #[arg(long, default_value_t = 0)]
        start: u32,
        #[arg(long, default_value_t = 20)]
        limit: u32,
        #[arg(long, value_enum)]
        status: Option<CloudDlFilter>,
    },
    Query {
        task_ids: Vec<u64>,
    },
    Cancel {
        task_id: u64,
    },
    Delete {
        task_id: u64,
    },
    Clear,
}

#[derive(Debug, Subcommand)]
pub enum TicketsCommand {
    /// List available download speedup tickets.
    List,
    /// Redeem a download speedup ticket `priviledge_id`.
    Consume { priviledge_id: String },
}

#[derive(Debug, Subcommand)]
pub enum CryptoCommand {
    /// Generate a random or deterministic `devuid`.
    Devuid {
        #[arg(long)]
        pc_code: Option<String>,
        #[arg(long, default_value = "0")]
        cpu: String,
        #[arg(long, default_value = "0")]
        disk: String,
        #[arg(long, default_value = "001122334455")]
        mac: String,
        #[arg(long, default_value = "1A2B3C4D")]
        vol: String,
    },
    /// Compute the PCS upload chunk size for a file size (bytes or e.g. `10GiB`).
    ChunkSize { size: String },
    /// Compute lowercase hex MD5 of a local file (streaming).
    Md5 { path: PathBuf },
    /// Compute first-256 KiB `slice-md5` of a local file (streaming).
    SliceMd5 { path: PathBuf },
    /// Compute IEEE CRC-32 of a local file (streaming).
    Crc32 { path: PathBuf },
    /// Decrypt a Base64+RC4 `uinfo` payload into plaintext `sign_key`.
    SignKey { uk: u64, uinfo: String },
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Show the effective merged configuration.
    Show,
    /// Print default config and session file paths.
    Path,
    /// Write a starter `config.toml` if not already present.
    Init {
        #[arg(long)]
        force: bool,
    },
}
