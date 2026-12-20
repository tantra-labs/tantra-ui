//! The `tantra` binary entrypoint.

use std::process::ExitCode;

use tantra_app::args::{Command, parse};
use tantra_app::jobs_runtime::boot_recover;
use tantra_app::runner::{CliError, CommandOutcome, run, tantra_home_dir};
#[cfg(feature = "tui")]
use tantra_app::tui::{AgentConnection, TuiApp};

fn main() -> ExitCode {
    let cli = parse();
    // Crash recovery sweep of interrupted run journals (job & tool runs): only the
    // commands that own those journals perform it (gap 0010); serve/help/others never write.
    if matches!(cli.command, Command::Jobs(_) | Command::Tools(_)) {
        match tantra_home_dir() {
            Ok(home) => {
                let recovered = boot_recover(Some(&home));
                if recovered > 0 && !cli.quiet {
                    eprintln!(
                        "tantra: crash recovery normalized {recovered} interrupted run journal(s)"
                    );
                }
            }
            Err(e) => {
                eprintln!("tantra: error: {e}");
                return ExitCode::from(1);
            }
        }
    }
    match run(&cli) {
        Ok(outcome) => {
            match outcome {
                CommandOutcome::LaunchedTui => {
                    #[cfg(feature = "tui")]
                    {
                        let code = launch_tui(&cli);
                        if code != ExitCode::SUCCESS {
                            return code;
                        }
                    }
                    #[cfg(not(feature = "tui"))]
                    {
                        eprintln!("tantra: error: built without the `tui` feature");
                        return ExitCode::from(1);
                    }
                }
                CommandOutcome::Answer(answer) => {
                    if answer.is_empty() {
                        println!("(empty response)");
                    }
                }
                CommandOutcome::ChatCompleted => {}
                CommandOutcome::ScanResults { rows } => {
                    println!("tantra: scan returned {rows} rows")
                }
                CommandOutcome::JobsSuccess(msg) => println!("{msg}"),
                CommandOutcome::VerifySuccess { message, .. } => println!("{message}"),
                CommandOutcome::MemorySuccess(msg) => println!("{msg}"),
                CommandOutcome::PluginSuccess(msg) => println!("{msg}"),
                CommandOutcome::SkillsSuccess(msg) => println!("{msg}"),
                CommandOutcome::McpSuccess(msg) => println!("{msg}"),
                CommandOutcome::ToolsSuccess(msg) => println!("{msg}"),
                CommandOutcome::DoctorReport(report) => println!("{report}"),
                CommandOutcome::PurgeSuccess(msg) => println!("{msg}"),
                CommandOutcome::HealthReport(report) => println!("{report}"),
                CommandOutcome::DossierReport(report) => println!("{report}"),
                CommandOutcome::StrategySuccess(msg) => println!("{msg}"),
                CommandOutcome::ServeSuccess(msg) => println!("{msg}"),
                CommandOutcome::PaperSuccess(msg) => println!("{msg}"),
                CommandOutcome::ElephantReport(report) => println!("{report}"),
                CommandOutcome::StudyLoopReport(report) => println!("{report}"),
            }
            ExitCode::SUCCESS
        }
        Err(err) => match &err {
            CliError::MissingFile(msg) => {
                eprintln!("tantra: file error: {msg}");
                ExitCode::from(2)
            }
            CliError::VerificationFailed(msg) => {
                eprintln!("tantra: verification failed: {msg}");
                ExitCode::from(1)
            }
            other => {
                eprintln!("tantra: error: {other}");
                ExitCode::from(1)
            }
        },
    }
}

#[cfg(feature = "tui")]
fn launch_tui(cli: &tantra_app::args::CliArgs) -> ExitCode {
    use std::io::IsTerminal;
    use tantra_app::runner::resolve_catalog;
    use tantra_app::strategy_bridge::StrategyBridge;
    use tantra_app::strategy_source_fs::{FsStrategySource, discover_with_fs};

    if !std::io::stdout().is_terminal() {
        println!("tantra: tui would launch");
        return ExitCode::SUCCESS;
    }

    let (conn, label) = if let Some(url) = cli.server.clone() {
        let token = match cli.token_file.as_deref() {
            Some(path) => match std::fs::read_to_string(path) {
                Ok(t) => Some(t.trim().to_string()),
                Err(e) => {
                    eprintln!("tantra: cannot read --token-file: {}", e.kind());
                    return ExitCode::from(2);
                }
            },
            None => None,
        };
        let label = url.clone();
        (AgentConnection::Remote { url, token }, label)
    } else {
        let catalog = match resolve_catalog(cli.config.as_deref(), cli.model.as_deref()) {
            Ok(Some(c)) => c,
            Ok(None) => {
                eprintln!(
                    "tantra: no LLM configured — create tantra.jsonc (see tantra-agent/docs/design/provider-config.md) or pass --config <path>"
                );
                return ExitCode::from(2);
            }
            Err(e) => {
                eprintln!("tantra: {e}");
                return ExitCode::from(2);
            }
        };
        let label = cli.model.clone().unwrap_or_else(|| catalog.default_model());
        (
            AgentConnection::Embedded {
                catalog,
                model: cli.model.clone(),
            },
            label,
        )
    };

    let strategies = match discover_with_fs(&FsStrategySource::default()) {
        Ok(found) => found,
        Err(e) => {
            eprintln!(
                "tantra: strategy manifests unavailable ({e}); showing builtin strategies only"
            );
            StrategyBridge::discover_strategies()
        }
    };
    let mut app = TuiApp::with_strategies(strategies).with_model_name(label);
    if cli.skip_permissions {
        app.auto_approve = true;
    }
    if let Some(ref msg) = cli.message {
        app.submit_prompt(msg.clone());
    }

    let rt = tokio::runtime::Runtime::new().expect("failed to start tokio runtime");

    if let Err(e) = rt.block_on(tantra_app::tui::run_terminal(app, conn)) {
        eprintln!("tantra: tui error: {e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
