//! Link between the TUI and the agent over ACP (embedded host or runtime `/api/v2/acp`).

use agent_client_protocol::v1::schema::StopReason;
use tantra_agent_acp::ClientEvent;

pub use crate::ask_acp::{
    AgentConnection, RUNTIME_ACP_PATH, SYSTEM_PROMPT, acp_url, connect, embedded_host,
};
use crate::tui::agent_chat::AgentStreamUpdate;
/// Map an ACP client event to a transcript update (`None` = not shown).
pub fn map_client_event(ev: ClientEvent) -> Option<AgentStreamUpdate> {
    match ev {
        ClientEvent::Text(t) => Some(AgentStreamUpdate::Token(t)),
        ClientEvent::Thought(_) => None,
        ClientEvent::ToolStarted {
            call_id,
            tool,
            title,
        } => Some(AgentStreamUpdate::ToolStarted {
            call_id,
            name: tool,
            summary: title,
        }),
        ClientEvent::ToolFinished {
            call_id,
            tool,
            ok,
            elapsed_ms,
            blocks,
            ..
        } => Some(AgentStreamUpdate::ToolFinished {
            call_id,
            name: tool,
            ok,
            elapsed_ms,
            blocks,
        }),
        ClientEvent::TurnEnded(
            StopReason::EndTurn | StopReason::MaxTokens | StopReason::Cancelled,
        ) => Some(AgentStreamUpdate::Finished),
        ClientEvent::TurnEnded(other) => {
            Some(AgentStreamUpdate::Error(format!("turn ended: {other:?}")))
        }
        ClientEvent::Error(e) => Some(AgentStreamUpdate::Error(e)),
    }
}
