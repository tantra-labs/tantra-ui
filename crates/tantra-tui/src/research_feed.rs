//! Live research dossier feed over the runtime `/api/v2/stream` `research` channel.
//!
//! A background task subscribes, and for each `research` event fetches the
//! dossier, builds the view model and hands a [`ResearchUpdate`] to the render
//! loop through a bounded channel (drained each tick in `terminal.rs`).

use std::time::Duration;

use futures::{SinkExt, StreamExt};
use tantra_runtime_client::RuntimeClient;
use tantra_ui_core::{ResearchDossierViewModel, dossier_text_lines};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

const BACKOFF_START: Duration = Duration::from_secs(2);
const BACKOFF_CAP: Duration = Duration::from_secs(60);

/// A rendered dossier ready to open as a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResearchUpdate {
    /// Dossier id.
    pub dossier_id: String,
    /// Pane title.
    pub title: String,
    /// Text lines.
    pub lines: Vec<String>,
}

/// The subscribe frame for the `research` channel (all dossiers).
pub fn subscribe_frame() -> String {
    r#"{"op":"subscribe","channel":"research"}"#.to_string()
}

/// Extract `data.dossier_id` from a research event frame; `None` otherwise.
pub fn parse_research_event(frame: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(frame).ok()?;
    if v.get("type")?.as_str()? != "event" || v.get("channel")?.as_str()? != "research" {
        return None;
    }
    Some(v.get("data")?.get("dossier_id")?.as_str()?.to_string())
}

/// Build a pane update from a dossier view model.
pub fn research_update(vm: &ResearchDossierViewModel) -> ResearchUpdate {
    ResearchUpdate {
        dossier_id: vm.dossier_id.clone(),
        title: format!("Research · {}", vm.use_case_label),
        lines: dossier_text_lines(vm),
    }
}

async fn fetch_update(client: &RuntimeClient, id: &str) -> Result<ResearchUpdate, String> {
    let resp = client
        .research_dossier(id)
        .await
        .map_err(|e| format!("fetch {id}: {e}"))?;
    let vm = ResearchDossierViewModel::from_dossier(&resp.dossier)
        .map_err(|e| format!("view {id}: {e}"))?;
    Ok(research_update(&vm))
}

/// One connected session. Returns `Ok(true)` once connected (for backoff
/// reset) when the stream ends, `Err` on connect failure, and `Ok(false)` if
/// the receiver closed.
async fn session(
    client: &RuntimeClient,
    token: Option<&str>,
    tx: &mpsc::Sender<Result<ResearchUpdate, String>>,
) -> Result<bool, String> {
    let mut req = client
        .stream_ws_url()
        .into_client_request()
        .map_err(|e| e.to_string())?;
    if let Some(t) = token {
        let hv = format!("Bearer {t}").parse().map_err(
            |e: tokio_tungstenite::tungstenite::http::header::InvalidHeaderValue| e.to_string(),
        )?;
        req.headers_mut().insert("Authorization", hv);
    }
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .map_err(|e| e.to_string())?;
    ws.send(Message::Text(subscribe_frame()))
        .await
        .map_err(|e| e.to_string())?;
    while let Some(msg) = ws.next().await {
        if tx.is_closed() {
            return Ok(false);
        }
        match msg {
            Ok(Message::Text(t)) => {
                if let Some(id) = parse_research_event(&t) {
                    if tx.send(fetch_update(client, &id).await).await.is_err() {
                        return Ok(false);
                    }
                }
            }
            Ok(Message::Ping(p)) => {
                if ws.send(Message::Pong(p)).await.is_err() {
                    break;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => {}
        }
    }
    Ok(true)
}

/// Spawn the reconnecting research feed task.
pub fn spawn_research_feed(
    base: String,
    token: Option<String>,
    tx: mpsc::Sender<Result<ResearchUpdate, String>>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut backoff = BACKOFF_START;
        while !tx.is_closed() {
            if let Ok(client) = RuntimeClient::new(&base, token.clone()) {
                match session(&client, token.as_deref(), &tx).await {
                    Ok(false) => return,
                    Ok(true) => backoff = BACKOFF_START,
                    Err(_) => {}
                }
            }
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(BACKOFF_CAP);
        }
    })
}
