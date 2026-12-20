//! ACP connection shared by `tantra ask` and the TUI (ungated: works with `--no-default-features`).

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use tantra_agent_acp::{
    AcpClient, AcpError, AgentHost, ClientEvent, ClientOptions, ModelCatalog, StaticCatalog,
    connect_embedded, connect_ws,
};
use tantra_agent_chat::{InMemorySessionStore, ToolRegistry, TurnConfig};
use tantra_agent_llm::LlmProvider;
use tokio::sync::mpsc;

use crate::args::CliArgs;
use crate::runner::CliError;

/// System prompt for the embedded agent.
pub const SYSTEM_PROMPT: &str = "You are Tantra, an intelligent quantitative finance and algorithmic trading assistant for Indian equities (NSE/BSE).";

/// Where the agent lives.
#[derive(Clone)]
pub enum AgentConnection {
    /// In-process agent host using the local model catalog.
    Embedded {
        /// Model catalog (from `tantra.jsonc`).
        catalog: Arc<dyn ModelCatalog>,
        /// Initial model id override.
        model: Option<String>,
    },
    /// Runtime ACP websocket endpoint (full runtime tool set).
    Remote {
        /// `ws://host:port/api/v2/acp` (a bare `ws://host:port` gets that path).
        url: String,
        /// Bearer token (never logged).
        token: Option<String>,
    },
}

impl fmt::Debug for AgentConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Embedded { model, .. } => f
                .debug_struct("Embedded")
                .field("model", model)
                .finish_non_exhaustive(),
            Self::Remote { url, token } => f
                .debug_struct("Remote")
                .field("url", url)
                .field("token", &token.as_ref().map(|_| "[REDACTED]"))
                .finish(),
        }
    }
}

/// Build the embedded agent host: strategy and presentation tools.
pub fn embedded_host(catalog: Arc<dyn ModelCatalog>) -> Arc<AgentHost> {
    let mut registry = ToolRegistry::new();
    registry.register_all(tantra_agent_chat_tools::catalog::create_strategy_tools(
        None,
    ));
    registry.register_all(tantra_agent_chat_tools::catalog::create_presentation_tools());
    Arc::new(AgentHost {
        system_prompt: format!(
            "{SYSTEM_PROMPT}\n\n{}",
            tantra_agent_chat_tools::PRESENT_VIEW_GUIDANCE
        ),
        tools: Arc::new(registry.snapshot()),
        store: Arc::new(InMemorySessionStore::new()),
        catalog,
        turn_config: TurnConfig::default(),
        max_sessions: 4,
    })
}

/// Open a fresh ACP session.
pub async fn connect(
    conn: &AgentConnection,
    approve: Arc<AtomicBool>,
) -> Result<(AcpClient, mpsc::Receiver<ClientEvent>), AcpError> {
    match conn {
        AgentConnection::Embedded { catalog, model } => {
            let opts = ClientOptions {
                approve: Some(approve),
                model: model.clone(),
                ..Default::default()
            };
            connect_embedded(embedded_host(Arc::clone(catalog)), opts).await
        }
        AgentConnection::Remote { url, token } => {
            let opts = ClientOptions {
                approve: Some(approve),
                ..Default::default()
            };
            connect_ws(&acp_url(url), token.as_deref(), opts).await
        }
    }
}

/// Default ACP path on the runtime (canonical `/api/v2`, `acp_ws_handler`).
pub const RUNTIME_ACP_PATH: &str = "/api/v2/acp";

/// Complete a `--server` URL: a bare `ws://host:port` (no path) gets [`RUNTIME_ACP_PATH`].
pub fn acp_url(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    let after_scheme = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    if after_scheme.contains('/') {
        trimmed.to_string()
    } else {
        format!("{trimmed}{RUNTIME_ACP_PATH}")
    }
}

/// Prefix the persona onto the prompt (the ACP host owns the system prompt).
pub fn persona_prompt(persona: Option<&str>, prompt: &str) -> String {
    match persona {
        Some(p) => format!(
            "[Persona: you are the Tantra {p} agent. Analyze Indian equity markets, microstructure, and risk strictly from this perspective.]\n\n{prompt}"
        ),
        None => prompt.to_string(),
    }
}

/// Choose the ACP connection for `tantra ask`: `--server` wins, then an injected/resolved
/// provider (wrapped in a one-model catalog), else `NotWired`.
pub fn select_connection(
    cli: &CliArgs,
    provider: Option<Arc<dyn LlmProvider>>,
) -> Result<AgentConnection, CliError> {
    if let Some(url) = cli.server.clone() {
        let token = match cli.token_file.as_deref() {
            Some(path) => Some(
                std::fs::read_to_string(path)
                    .map_err(|e| {
                        CliError::Execution(format!("cannot read --token-file: {}", e.kind()))
                    })?
                    .trim()
                    .to_string(),
            ),
            None => None,
        };
        return Ok(AgentConnection::Remote { url, token });
    }
    let provider = provider.ok_or_else(|| CliError::NotWired("no LLM configured — add a provider to tantra.jsonc (see tantra-agent/docs/design/provider-config.md) or pass --config".to_string()))?;
    let id = provider.model_name().to_string();
    let catalog: Arc<dyn ModelCatalog> =
        Arc::new(StaticCatalog::new().with_model(&id, &id, provider));
    Ok(AgentConnection::Embedded {
        catalog,
        model: None,
    })
}
