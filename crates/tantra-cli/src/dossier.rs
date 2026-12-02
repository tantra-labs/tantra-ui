//! `tantra dossier list|show`: research dossiers from the runtime (tantra-ui plan 0012 / gap 0012).

use tantra_runtime_api::client::{BlockingRuntimeClient, ClientError};
use tantra_runtime_api::{ResearchDossierResponse, ResearchDossiersListResponse};
use tantra_ui_core::{ResearchDossierViewModel, dossier_text_lines};

use crate::args::{DossierArgs, OutputFormat};
use crate::runner::{CliError, CommandOutcome, resolve_cli_runtime};

fn enum_text<T: serde::Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::from("?"),
    }
}

fn json_text<T: serde::Serialize>(v: &T) -> Result<String, CliError> {
    serde_json::to_string_pretty(v).map_err(|e| CliError::Execution(e.to_string()))
}

/// Plain-text rendering of a dossier list response.
pub fn format_dossier_list(resp: &ResearchDossiersListResponse) -> String {
    if resp.dossiers.is_empty() {
        return "No research dossiers yet.".to_string();
    }
    resp.dossiers
        .iter()
        .map(|d| {
            format!(
                "{} {} {} claimed:{} server:{} — {}",
                d.created_at,
                d.dossier_id,
                enum_text(&d.use_case),
                enum_text(&d.claimed_status),
                enum_text(&d.server_status),
                d.question
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Plain-text rendering of one dossier response.
pub fn format_dossier_show(resp: &ResearchDossierResponse) -> Result<String, CliError> {
    let vm = ResearchDossierViewModel::from_dossier(&resp.dossier)
        .map_err(|e| CliError::Execution(e.to_string()))?;
    let mut lines = dossier_text_lines(&vm);
    lines.push(format!(
        "Server check: {} · checked [{}] · unverifiable [{}]",
        enum_text(&resp.server_check.status),
        resp.server_check.checked.join(", "),
        resp.server_check.unverifiable.join(", ")
    ));
    Ok(lines.join("\n"))
}

fn resolve(server: Option<&str>) -> (String, Option<String>) {
    match server {
        Some(s) => {
            let base = s.trim_end_matches('/').to_string();
            let token = resolve_cli_runtime(Some(&base)).and_then(|(_, t)| t);
            (base, token)
        }
        None => resolve_cli_runtime(None).unwrap_or_else(|| {
            (
                tantra_tui::market_feed::DEFAULT_RUNTIME_BASE.to_string(),
                None,
            )
        }),
    }
}

fn map_err(e: ClientError, base: &str, id: Option<&str>) -> CliError {
    match e {
        ClientError::Unreachable(m) => {
            CliError::Execution(format!("cannot reach runtime at {base}: {m}"))
        }
        ClientError::Http { status: 404, .. } if id.is_some() => {
            CliError::Execution(format!("no dossier {}", id.unwrap_or_default()))
        }
        other => CliError::Execution(other.to_string()),
    }
}

/// Run a `dossier` subcommand against the runtime.
pub fn run_dossier(args: &DossierArgs) -> Result<CommandOutcome, CliError> {
    match args {
        DossierArgs::List {
            limit,
            server,
            format,
        } => {
            let (base, token) = resolve(server.as_deref());
            let client =
                BlockingRuntimeClient::new(&base, token).map_err(|e| map_err(e, &base, None))?;
            let resp = client
                .research_dossiers(*limit)
                .map_err(|e| map_err(e, &base, None))?;
            let text = match format {
                OutputFormat::Text => format_dossier_list(&resp),
                OutputFormat::Json => json_text(&resp)?,
            };
            Ok(CommandOutcome::DossierReport(text))
        }
        DossierArgs::Show { id, server, format } => {
            let (base, token) = resolve(server.as_deref());
            let client = BlockingRuntimeClient::new(&base, token)
                .map_err(|e| map_err(e, &base, Some(id)))?;
            let resp = client
                .research_dossier(id)
                .map_err(|e| map_err(e, &base, Some(id)))?;
            let text = match format {
                OutputFormat::Text => format_dossier_show(&resp)?,
                OutputFormat::Json => json_text(&resp)?,
            };
            Ok(CommandOutcome::DossierReport(text))
        }
    }
}
