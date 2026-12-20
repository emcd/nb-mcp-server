use anyhow::{Result, anyhow};
use nb_mcp_server::{Config, mcp, nb::ResolutionMode, parse_nbrc_mode, paths};
use tracing_subscriber::{
    EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt,
};

fn parse_args() -> Result<Config> {
    let mut config = Config {
        allow_top_level_notes: env_flag_enabled(
            "NB_MCP_ALLOW_TOP_LEVEL_NOTES",
        ),
        allow_commit_signing: env_flag_enabled("NB_MCP_ALLOW_COMMIT_SIGNING"),
        allow_network: env_flag_enabled("NB_MCP_ALLOW_NETWORK"),
        initialize_lfs: env_flag_enabled("NB_MCP_INITIALIZE_LFS"),
        allow_nontextual_without_lfs: env_flag_enabled(
            "NB_MCP_ALLOW_NONTEXTUAL_WITHOUT_LFS",
        ),
        ..Default::default()
    };
    // Effective nbrc mode source: CLI value wins over the env var.
    // Every recognized occurrence is validated as it is consumed,
    // so an invalid value can never be masked by a later valid one;
    // the env var is validated independently (present-but-invalid,
    // including non-UTF-8, is an error — distinct from absent).
    let mut nbrc_mode_cli: Option<ResolutionMode> = None;
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--notebook" | "-n" => {
                config.notebook = args.next();
            },
            "--allow-commit-signing" => {
                config.allow_commit_signing = true;
            },
            "--allow-network" => {
                config.allow_network = true;
            },
            "--initialize-lfs" => {
                config.initialize_lfs = true;
            },
            "--allow-nontextual-without-lfs" => {
                config.allow_nontextual_without_lfs = true;
            },
            "--nbrc-mode" => {
                let value = args.next().ok_or_else(|| {
                    anyhow!(
                        "--nbrc-mode requires a value: expected one of \
                         ignore, parse, evaluate"
                    )
                })?;
                nbrc_mode_cli =
                    Some(parse_nbrc_mode(&value).map_err(|message| {
                        anyhow!("{message} (from --nbrc-mode)")
                    })?);
            },
            "--no-create-notebook" => {
                config.create_notebook = false;
            },
            "--allow-top-level-notes" => {
                config.allow_top_level_notes = true;
            },
            "--show-paths" => {
                config.show_paths = true;
            },
            "--version" => {
                println!("nb-mcp {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            },
            "--help" | "-h" => {
                eprintln!("nb-mcp: MCP server for nb note-taking");
                eprintln!();
                eprintln!("Usage: nb-mcp [OPTIONS]");
                eprintln!();
                eprintln!("Options:");
                eprintln!(
                    "  -n, --notebook <NAME>  Default notebook (overrides NB_MCP_NOTEBOOK)"
                );
                eprintln!("      --allow-commit-signing");
                eprintln!(
                    "                            Defer commit signing to your git config (default: suppress)"
                );
                eprintln!(
                    "      --allow-network    Allow URL import fetches (trusted URLs only)"
                );
                eprintln!(
                    "      --initialize-lfs   Initialize Git LFS in newly created notebooks"
                );
                eprintln!("      --allow-nontextual-without-lfs");
                eprintln!(
                    "                            Admit binary imports without LFS backing"
                );
                eprintln!(
                    "      --nbrc-mode <MODE> Store selection: ignore, parse (default), or evaluate"
                );
                eprintln!(
                    "      --no-create-notebook  Disable automatic notebook creation"
                );
                eprintln!("      --allow-top-level-notes");
                eprintln!(
                    "                            Allow new notes at notebook root"
                );
                eprintln!(
                    "      --show-paths       Show notebook path and state directory"
                );
                eprintln!("      --version          Show version");
                eprintln!("  -h, --help             Show this help");
                std::process::exit(0);
            },
            _ => {
                if let Some(value) = arg.strip_prefix("--nbrc-mode=") {
                    nbrc_mode_cli =
                        Some(parse_nbrc_mode(value).map_err(|message| {
                            anyhow!("{message} (from --nbrc-mode)")
                        })?);
                }
                // Ignore unknown args for forward compatibility
                // (the retired --no-commit-signing lands here).
            },
        }
    }

    let env_mode = env_nbrc_mode()?;
    if let Some(mode) = nbrc_mode_cli {
        config.nbrc_mode = mode;
    } else if let Some(mode) = env_mode {
        config.nbrc_mode = mode;
    }

    Ok(config)
}

/// Read `NB_MCP_NBRC_MODE` distinguishing absent (Ok(None)) from
/// present-but-invalid (Err), including non-UTF-8 values: a present
/// env var is a recognized mode source and must never degrade to
/// "absent" through a `var()` error.
fn env_nbrc_mode() -> Result<Option<ResolutionMode>> {
    match std::env::var_os("NB_MCP_NBRC_MODE") {
        None => Ok(None),
        Some(value) => match value.to_str() {
            Some(text) => parse_nbrc_mode(text).map(Some).map_err(|message| {
                anyhow!("{message} (from NB_MCP_NBRC_MODE)")
            }),
            None => Err(anyhow!(
                "invalid nbrc mode value in NB_MCP_NBRC_MODE (not valid \
                 UTF-8): expected one of ignore, parse, evaluate"
            )),
        },
    }
}

fn env_flag_enabled(name: &str) -> bool {
    std::env::var(name).ok().is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

async fn show_paths(config: &Config) -> Result<()> {
    let nb_config = config.to_nb_api_config();
    let nb = nb_api::NbClient::new(&nb_config)?;
    let notebook_path =
        nb.show_notebook_path(nb_config.notebook.as_deref()).await?;
    let log_path = paths::get_log_path();
    let state_dir = log_path.parent().unwrap_or(log_path.as_path());
    println!("notebook_path: {}", notebook_path.display());
    println!("state_dir: {}", state_dir.display());
    Ok(())
}

/// Set up logging to both stderr and a file.
///
/// - Stderr: For immediate feedback during development
/// - File: For persistent logs in `~/.local/state/nb-mcp/{project}--{worktree}.log`
fn setup_logging() {
    let env_filter = EnvFilter::from_default_env()
        .add_directive(tracing::Level::INFO.into());

    // Stderr layer (compact, for console)
    let stderr_layer = fmt::layer().with_writer(std::io::stderr).compact();

    // File layer (with timestamps, for debugging)
    let file_layer = match setup_file_logging() {
        Some((writer, guard)) => {
            // Keep the guard alive by leaking it (file logger lives for process lifetime)
            std::mem::forget(guard);
            Some(fmt::layer().with_writer(writer).with_ansi(false))
        },
        None => None,
    };

    tracing_subscriber::registry()
        .with(env_filter)
        .with(stderr_layer)
        .with(file_layer)
        .init();
}

/// Set up file logging, returning the writer and guard.
///
/// Returns `None` if the log directory cannot be created.
fn setup_file_logging() -> Option<(
    tracing_appender::non_blocking::NonBlocking,
    tracing_appender::non_blocking::WorkerGuard,
)> {
    let log_path = paths::get_log_path();
    let log_dir = log_path.parent()?;
    let log_filename = log_path.file_name()?.to_str()?;

    // Ensure log directory exists
    paths::ensure_dir(log_dir).ok()?;

    // Create a non-blocking file appender
    let file_appender =
        tracing_appender::rolling::never(log_dir, log_filename);
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    Some((non_blocking, guard))
}

#[tokio::main]
async fn main() -> Result<()> {
    let config = parse_args()?;
    if config.show_paths {
        show_paths(&config).await?;
        return Ok(());
    }

    setup_logging();

    let log_path = paths::get_log_path();
    tracing::info!(log_file = %log_path.display(), "logging initialized");

    mcp::run(config).await
}
