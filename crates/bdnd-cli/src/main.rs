//! `bdnd` CLI entry point.

mod cli;
mod commands;
mod config;
mod output;

use clap::{CommandFactory, Parser};
use cli::{Cli, Command};
use config::CliConfig;
use std::process;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let filter = if cli.verbose {
        EnvFilter::new("bdnd=debug,bdnd_cli=debug")
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"))
    };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .try_init();

    if let Err(err) = dispatch(cli).await {
        eprintln!("error: {err}");
        let code = match err {
            bdnd::Error::NotAuthenticated => 2,
            bdnd::Error::Cancelled => 130,
            _ => 1,
        };
        process::exit(code);
    }
}

async fn dispatch(cli: Cli) -> bdnd::Result<()> {
    if let Command::Completions { shell } = cli.command {
        let mut cmd = Cli::command();
        clap_complete::generate(shell, &mut cmd, "bdnd", &mut std::io::stdout());
        return Ok(());
    }

    let cfg_path = CliConfig::resolve_config_path(&cli)?;
    let mut cfg = CliConfig::load(&cfg_path)?;
    cfg.merge_cli(&cli);

    match cli.command {
        Command::Crypto { action } => commands::crypto::run(action, cli.json),
        Command::Config { action } => commands::config::run(action, &cfg_path, &cfg, cli.json),
        other => {
            let client = cfg.to_builder(cli.verbose)?.build_and_load().await?;
            match other {
                Command::Auth { action } => commands::auth::run(&client, action, cli.json).await,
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
                    commands::fs::rm(&client, &paths, !no_wait, cli.json).await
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
                    commands::recycle::run(&client, action, cli.json).await
                }
                Command::CloudDl { action } => {
                    commands::cloud_dl::run(&client, action, cli.json).await
                }
                Command::Tickets { action } => {
                    commands::tickets::run(&client, action, cli.json).await
                }
                Command::Crypto { .. } | Command::Config { .. } | Command::Completions { .. } => {
                    unreachable!()
                }
            }
        }
    }
}
