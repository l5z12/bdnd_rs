//! `bdnd` CLI & TUI entry point.

mod cli;
mod commands;
mod config;
mod tui;
mod ui;

use clap::{CommandFactory, Parser};
use cli::{Cli, Command};
use config::CliConfig;
use std::io::IsTerminal;
use std::process;
use tracing_subscriber::EnvFilter;

fn main() {
    // Match Unix's 8 MiB main-thread stack so unoptimized Windows debug builds never overflow
    // during deep `clap_complete` traversal or `ratatui` modal dispatch.
    let handle = std::thread::Builder::new()
        .name("bdnd-main".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("failed to build tokio runtime");
            rt.block_on(async_main());
        })
        .expect("failed to spawn main thread");
    if handle.join().is_err() {
        process::exit(1);
    }
}

async fn async_main() {
    let cli = Cli::parse();
    ui::theme::init_color(cli.no_color || cli.json);

    let filter = if cli.verbose {
        EnvFilter::new("bdnd=debug,bdnd_cli=debug")
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"))
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init();

    if let Err(err) = Box::pin(dispatch(cli)).await {
        eprintln!("{} {err}", ui::theme::error("error:"));
        let code = match err {
            bdnd::Error::NotAuthenticated => 2,
            bdnd::Error::Cancelled => 130,
            _ => 1,
        };
        process::exit(code);
    }
}

async fn dispatch(mut cli: Cli) -> bdnd::Result<()> {
    let Some(command) = cli.command.take() else {
        if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() && !cli.json {
            let cfg_path = CliConfig::resolve_config_path(&cli)?;
            let mut cfg = CliConfig::load(&cfg_path)?;
            cfg.merge_cli(&cli);
            let client = cfg.to_builder(cli.verbose)?.build_and_load().await?;
            return Box::pin(tui::run(client, "/".to_owned())).await;
        }
        let mut cmd = Cli::command();
        let _ = cmd.print_help();
        println!();
        return Ok(());
    };

    if let Command::Completions { shell } = command {
        let mut cmd = Cli::command();
        clap_complete::generate(shell, &mut cmd, "bdnd", &mut std::io::stdout());
        return Ok(());
    }

    let cfg_path = CliConfig::resolve_config_path(&cli)?;
    let mut cfg = CliConfig::load(&cfg_path)?;
    cfg.merge_cli(&cli);

    match command {
        Command::Init(args) => {
            Box::pin(commands::init::run(
                args,
                &cfg_path,
                cfg,
                cli.yes,
                cli.verbose,
                cli.json,
            ))
            .await
        }
        Command::Crypto { action } => commands::crypto::run(action, cli.json),
        Command::Config { action } => commands::config::run(action, &cfg_path, &cfg, cli.json),
        other => {
            let client = cfg.to_builder(cli.verbose)?.build_and_load().await?;
            match other {
                Command::Tui { path } => Box::pin(tui::run(client, path)).await,
                Command::Auth { action } => {
                    Box::pin(commands::auth::run(&client, action, cli.json)).await
                }
                Command::Whoami => commands::auth::whoami(&client, cli.json).await,
                Command::Ls {
                    path,
                    order,
                    desc,
                    limit,
                    all,
                } => commands::fs::ls(&client, &path, &order, desc, limit, all, cli.json).await,
                Command::Stat {
                    paths,
                    dlink,
                    blocks,
                    thumb,
                } => commands::fs::stat(&client, &paths, dlink, blocks, thumb, cli.json).await,
                Command::Tree { path, max_depth } => {
                    commands::fs::tree(&client, &path, max_depth, cli.json).await
                }
                Command::Search {
                    keyword,
                    dir,
                    page,
                    num,
                    all,
                    no_recursive,
                } => {
                    commands::fs::search(
                        &client,
                        &keyword,
                        dir.as_deref(),
                        page,
                        num,
                        all,
                        !no_recursive,
                        cli.json,
                    )
                    .await
                }
                Command::Mkdir { path, parents } => {
                    commands::fs::mkdir(&client, &path, parents, cli.json).await
                }
                Command::Cp {
                    sources,
                    dest,
                    ondup,
                    no_wait,
                } => {
                    commands::fs::copy_or_move(
                        &client, true, &sources, &dest, &ondup, !no_wait, cli.json,
                    )
                    .await
                }
                Command::Mv {
                    sources,
                    dest,
                    ondup,
                    no_wait,
                } => {
                    commands::fs::copy_or_move(
                        &client, false, &sources, &dest, &ondup, !no_wait, cli.json,
                    )
                    .await
                }
                Command::Rename { path, new_name } => {
                    commands::fs::rename(&client, &path, &new_name, cli.json).await
                }
                Command::Rm { paths, no_wait } => {
                    commands::fs::rm(&client, &paths, !no_wait, cli.yes, cli.json).await
                }
                Command::Quota => commands::fs::quota(&client, cli.json).await,
                Command::Diff {
                    cursor,
                    all,
                    no_blocks,
                } => {
                    commands::fs::diff(&client, cursor.as_deref(), all, !no_blocks, cli.json).await
                }
                Command::Upload {
                    local,
                    remote,
                    recursive,
                    no_rapid,
                    no_resume,
                    no_part_commit,
                    concurrency,
                    rtype,
                } => {
                    commands::transfer::upload(
                        &client,
                        &local,
                        &remote,
                        recursive,
                        !no_rapid,
                        !no_resume,
                        !no_part_commit,
                        concurrency,
                        &rtype,
                        cli.json,
                    )
                    .await
                }
                Command::Download {
                    remote,
                    local,
                    no_resume,
                    no_verify,
                    concurrency,
                    chunk_size,
                    eck,
                } => {
                    commands::transfer::download(
                        &client,
                        &remote,
                        &local,
                        !no_resume,
                        !no_verify,
                        concurrency,
                        chunk_size.as_deref(),
                        eck,
                        cli.json,
                    )
                    .await
                }
                Command::Locate { remote, eck } => {
                    commands::transfer::locate(&client, &remote, eck, cli.json).await
                }
                Command::Share { action } => commands::share::run(&client, action, cli.json).await,
                Command::Recycle { action } => {
                    commands::recycle::run(&client, action, cli.yes, cli.json).await
                }
                Command::CloudDl { action } => {
                    commands::cloud_dl::run(&client, action, cli.yes, cli.json).await
                }
                Command::Tickets { action } => {
                    commands::tickets::run(&client, action, cli.json).await
                }
                Command::Init(_)
                | Command::Crypto { .. }
                | Command::Config { .. }
                | Command::Completions { .. } => {
                    unreachable!()
                }
            }
        }
    }
}
