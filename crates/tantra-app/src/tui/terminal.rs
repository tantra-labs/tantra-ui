//! Interactive terminal event loop; agent turns run over ACP.

use std::io::{self, Stdout};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crossterm::cursor::Show;
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste, Event, EventStream};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use futures::StreamExt;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use tantra_agent_acp::{AcpClient, ClientEvent};
use tokio::sync::{Mutex, mpsc};

use crate::tui::agent_chat::{AgentMessage, AgentRole, AgentStreamUpdate};
use crate::tui::agent_link::{AgentConnection, connect, map_client_event};
use crate::tui::app::TuiApp;
use crate::tui::market_feed::{PriceFeed, PriceFeedError, PriceStatus, resolve_runtime_target};
use crate::tui::ui;
use rust_decimal::Decimal;

/// Run the interactive Ratatui terminal workstation.
///
/// Connects to the agent (embedded or remote ACP) before entering raw mode,
/// then streams turn events into the AgentChat tab.
pub async fn run_terminal(mut app: TuiApp, conn: AgentConnection) -> Result<(), io::Error> {
    let approve = Arc::new(AtomicBool::new(app.auto_approve));
    let cfg_runtime = config_runtime();
    let (base, runtime_token) = resolve_runtime_target(
        &conn,
        cfg_runtime
            .as_ref()
            .map(|e| (e.url.as_str(), e.token.as_deref())),
    );
    app.runtime_base = base;
    let (client, ev_rx) = tokio::time::timeout(
        Duration::from_secs(15),
        connect(&conn, Arc::clone(&approve)),
    )
    .await
    .map_err(|_| io::Error::other("agent connection timed out"))?
    .map_err(|e| io::Error::other(connect_error_message(&conn, &e.to_string())))?;

    install_panic_hook();
    enable_raw_mode()?;
    let _guard = TerminalGuard;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableBracketedPaste)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // `_guard` restores the terminal on every exit path (return, `?`, unwind).
    run_loop(
        &mut terminal,
        &mut app,
        conn,
        approve,
        client,
        ev_rx,
        runtime_token,
    )
    .await
}

/// Best-effort terminal restore: leave raw mode and the alternate screen,
/// disable bracketed paste, and show the cursor.
/// Idempotent and infallible (errors are ignored), so it is safe from a panic hook or `Drop`.
pub fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        DisableBracketedPaste,
        LeaveAlternateScreen,
        Show
    );
}

/// RAII guard that restores the terminal when dropped.
pub struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

/// Install (once) a panic hook that restores the terminal before the previous hook prints.
/// Needed because the release profile uses `panic = "abort"`, so `Drop` never runs.
pub fn install_panic_hook() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    INSTALLED.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore_terminal();
            prev(info);
        }));
    });
}

/// Resolves when SIGTERM or SIGHUP arrives (never on non-unix).
#[cfg(unix)]
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let (Ok(mut term), Ok(mut hup)) = (
        signal(SignalKind::terminate()),
        signal(SignalKind::hangup()),
    ) else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = hup.recv() => {}
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() {
    std::future::pending::<()>().await
}

/// Outcome of a client call run off the render loop.
enum BgResult {
    ModelSet(String),
    ModelFailed(String),
    ModelTimeout,
    PromptFailed(String),
    Reconnected(Box<(AcpClient, mpsc::Receiver<ClientEvent>)>),
    ReconnectFailed(String),
    ReconnectTimeout,
}

/// What to do with a session-reset request given whether a reconnect is already running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectAction {
    Spawn,
    IgnoreInFlight,
}

/// Decide whether a reset request starts a new reconnect task.
pub fn reconnect_action(in_flight: bool) -> ReconnectAction {
    if in_flight {
        ReconnectAction::IgnoreInFlight
    } else {
        ReconnectAction::Spawn
    }
}

/// `runtime` block of `tantra.jsonc` (discovered from cwd/user dir). A load or resolve failure
/// is non-fatal: warn and fall back to defaults.
fn config_runtime() -> Option<tantra_agent_llm::RuntimeEndpoint> {
    let loaded = match tantra_agent_llm::load_config(None) {
        Ok(l) => l,
        Err(tantra_agent_llm::ConfigError::NotFound { .. }) => return None,
        Err(e) => {
            eprintln!("warning: tantra.jsonc unreadable ({e}); using default runtime endpoint");
            return None;
        }
    };
    match tantra_agent_llm::resolve_runtime(&loaded, &|k| std::env::var(k).ok()) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("warning: tantra.jsonc runtime block unusable ({e}); using defaults");
            None
        }
    }
}

fn sync_models(app: &mut TuiApp, client: &AcpClient) {
    app.model_name = client.model().to_string();
    app.base_model_name = app.model_name.clone();
    app.available_models = client
        .models()
        .iter()
        .map(|m| (m.id.clone(), m.name.clone()))
        .collect();
}

fn system_msg(app: &mut TuiApp, text: String) {
    app.chat.push(AgentMessage::new(AgentRole::System, text));
}

async fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut TuiApp,
    conn: AgentConnection,
    approve: Arc<AtomicBool>,
    client: AcpClient,
    ev_rx: mpsc::Receiver<ClientEvent>,
    runtime_token: Option<String>,
) -> Result<(), io::Error> {
    let client = Arc::new(Mutex::new(client));
    let mut ev_rx = ev_rx;
    let mut events_open = true;
    sync_models(app, &*client.lock().await);
    let (bg_tx, mut bg_rx) = mpsc::channel::<BgResult>(8);
    let mut reconnecting = false;
    let mut keys = EventStream::new();
    let mut tick = tokio::time::interval(Duration::from_millis(30));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);

    let (rs_tx, mut rs_rx) = mpsc::channel(8);
    // Aborted on drop, so every return path below closes the feed socket.
    let _research_feed = crate::tui::research_feed::spawn_research_feed(
        app.runtime_base.clone(),
        runtime_token.clone(),
        rs_tx,
    );
    let feed = PriceFeed::new(app.runtime_base.clone(), runtime_token);
    let (px_tx, mut px_rx) = mpsc::channel::<(String, Result<Vec<Decimal>, PriceFeedError>)>(8);
    let (bars_tx, mut bars_rx) = mpsc::channel::<(
        String,
        Result<Vec<tantra_ui_core::strategy::MarketBar>, PriceFeedError>,
    )>(4);
    let mut last_req: Option<(String, std::time::Instant)> = None;

    loop {
        app.tick = app.tick.wrapping_add(1);

        // Price card: fetch daily bars when the focus changes or goes stale.
        if let Some(sym) = app.analysis.primary().map(str::to_string) {
            let due = match &last_req {
                Some((s, at)) => *s != sym || at.elapsed() >= Duration::from_secs(300),
                None => true,
            };
            if due {
                last_req = Some((sym.clone(), std::time::Instant::now()));
                app.price_status = PriceStatus::Loading(sym.clone());
                let feed = feed.clone();
                let tx = px_tx.clone();
                let from = chrono::Local::now().date_naive() - chrono::Days::new(120);
                tokio::spawn(async move {
                    let res = feed.daily_closes(&sym, from).await;
                    let _ = tx.send((sym, res)).await;
                });
            }
        }
        while let Ok((sym, res)) = px_rx.try_recv() {
            match res {
                Ok(closes) if closes.len() >= 2 => {
                    app.live.seed_history(&sym, closes);
                    app.live.connected = true;
                    app.price_status = PriceStatus::Ready(sym);
                }
                Ok(_) => {
                    app.price_status = PriceStatus::Failed {
                        symbol: sym,
                        error: PriceFeedError::NoBars.to_string(),
                    }
                }
                Err(e) => {
                    app.price_status = PriceStatus::Failed {
                        symbol: sym,
                        error: e.to_string(),
                    }
                }
            }
        }

        // Strategy run/tune/suggest: fetch real daily bars on demand.
        if let Some(sym) = app.take_bars_request() {
            let feed = feed.clone();
            let tx = bars_tx.clone();
            let from = chrono::Utc::now().date_naive() - chrono::Days::new(200);
            tokio::spawn(async move {
                let res = feed.daily_bars(&sym, from).await;
                let _ = tx.send((sym, res)).await;
            });
        }
        while let Ok((sym, res)) = bars_rx.try_recv() {
            app.apply_strategy_bars(sym, res.map_err(|e| e.to_string()));
        }

        while let Ok(r) = rs_rx.try_recv() {
            match r {
                Ok(u) => app.apply_research_update(u),
                Err(e) => app.apply_research_error(e),
            }
        }

        approve.store(app.auto_approve, Ordering::Relaxed);
        terminal.draw(|frame| ui::draw(frame, app))?;
        app.needs_redraw = false;

        if app.should_quit {
            break;
        }

        // Fresh session requested (/new, Ctrl+N).
        if app.reset_session {
            app.reset_session = false;
            match reconnect_action(reconnecting) {
                ReconnectAction::IgnoreInFlight => {
                    system_msg(app, "reconnect already in progress".to_string())
                }
                ReconnectAction::Spawn => {
                    reconnecting = true;
                    let conn = conn.clone();
                    let approve = Arc::clone(&approve);
                    let tx = bg_tx.clone();
                    tokio::spawn(async move {
                        let res = match tokio::time::timeout(
                            Duration::from_secs(10),
                            connect(&conn, approve),
                        )
                        .await
                        {
                            Ok(Ok(pair)) => BgResult::Reconnected(Box::new(pair)),
                            Ok(Err(e)) => BgResult::ReconnectFailed(e.to_string()),
                            Err(_) => BgResult::ReconnectTimeout,
                        };
                        let _ = tx.send(res).await;
                    });
                }
            }
        }

        // Drain agent events.
        while events_open {
            match ev_rx.try_recv() {
                Ok(ev) => {
                    if let Some(update) = map_client_event(ev) {
                        app.apply_stream_update(update);
                    }
                }
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    events_open = false;
                    app.apply_stream_update(AgentStreamUpdate::Error(
                        "agent connection closed".to_string(),
                    ));
                }
            }
        }

        while let Ok(r) = bg_rx.try_recv() {
            match r {
                BgResult::ModelSet(id) => {
                    app.model_name = id.clone();
                    app.base_model_name = id.clone();
                    system_msg(app, format!("Model set to {id}"));
                }
                BgResult::ModelFailed(e) => system_msg(app, format!("Model switch failed: {e}")),
                BgResult::ModelTimeout => {
                    system_msg(app, "model switch timed out after 10s".to_string())
                }
                BgResult::PromptFailed(e) => app.apply_stream_update(AgentStreamUpdate::Error(e)),
                BgResult::Reconnected(pair) => {
                    let (c, rx) = *pair;
                    *client.lock().await = c;
                    ev_rx = rx;
                    events_open = true;
                    sync_models(app, &*client.lock().await);
                    reconnecting = false;
                }
                BgResult::ReconnectFailed(e) => {
                    system_msg(app, format!("New session failed: {e}"));
                    reconnecting = false;
                }
                BgResult::ReconnectTimeout => {
                    system_msg(app, "reconnect timed out after 10s".to_string());
                    reconnecting = false;
                }
            }
        }

        if app.cancel_requested {
            app.cancel_requested = false;
            let client = Arc::clone(&client);
            tokio::spawn(async move { client.lock().await.cancel().await });
        }

        if let Some(id) = app.pending_model.take() {
            let client = Arc::clone(&client);
            let tx = bg_tx.clone();
            tokio::spawn(async move {
                let res = tokio::time::timeout(Duration::from_secs(10), async {
                    client.lock().await.set_model(&id).await
                })
                .await;
                let _ = tx
                    .send(match res {
                        Ok(Ok(())) => BgResult::ModelSet(id),
                        Ok(Err(e)) => BgResult::ModelFailed(e.to_string()),
                        Err(_) => BgResult::ModelTimeout,
                    })
                    .await;
            });
        }

        if let Some(prompt) = app.pending_prompt.take() {
            let client = Arc::clone(&client);
            let tx = bg_tx.clone();
            tokio::spawn(async move {
                if let Err(e) = client.lock().await.prompt(prompt).await {
                    let _ = tx.send(BgResult::PromptFailed(e.to_string())).await;
                }
            });
        }

        // Wake on input, resize, shutdown signal, or the render tick (token streaming).
        tokio::select! {
            _ = tick.tick() => {}
            _ = &mut shutdown => app.should_quit = true,
            ev = keys.next() => match ev {
                Some(Ok(Event::Key(key))) => app.on_key(key),
                Some(Ok(Event::Resize(w, h))) => {
                    app.on_resize(w, h);
                    let _ = terminal.autoresize();
                }
                Some(Ok(Event::Paste(text))) => app.on_paste(&text),
                Some(Ok(_)) => {}
                Some(Err(e)) => return Err(e),
                None => app.should_quit = true,
            },
        }
    }
    Ok(())
}

/// Map a terminal turn outcome to the transcript update: a clean finish, or an
/// error line the user can see (a failed provider, a refusal, a round limit).
pub fn turn_outcome_update(outcome: &tantra_agent_chat::TurnOutcome) -> AgentStreamUpdate {
    use tantra_agent_chat::TurnOutcome;
    match outcome {
        TurnOutcome::Completed | TurnOutcome::MaxTokens => AgentStreamUpdate::Finished,
        TurnOutcome::Failed { error } => AgentStreamUpdate::Error(error.message.clone()),
        TurnOutcome::Refused { reason } => AgentStreamUpdate::Error(format!("refused: {reason}")),
        TurnOutcome::RoundLimit { limit } => {
            AgentStreamUpdate::Error(format!("stopped after {limit} tool rounds"))
        }
        TurnOutcome::Stopped | TurnOutcome::Cancelled => {
            AgentStreamUpdate::Error("cancelled".to_string())
        }
    }
}

/// Human-readable connection failure, with a hint for the common wrong-URL cases.
pub fn connect_error_message(conn: &AgentConnection, err: &str) -> String {
    let mut msg = format!("agent connection failed: {err}");
    if let AgentConnection::Remote { url, .. } = conn {
        if err.contains("HTTP 404") {
            msg.push_str(&format!(
                "\n  {url} has no ACP endpoint. Point --server at the tantra runtime \
                 (tantra-ui-web/scripts/start-backend.sh, port 8000), e.g. \
                 ws://127.0.0.1:8000{}; port 8080 is the LLM server, not the runtime.",
                crate::tui::agent_link::RUNTIME_ACP_PATH
            ));
        } else if err.contains("onnection refused") || err.contains("unreachable") {
            msg.push_str(
                "\n  nothing is listening there — start the runtime: tantra-ui-web/scripts/start-backend.sh",
            );
        }
    }
    msg
}
