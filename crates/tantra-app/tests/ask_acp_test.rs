//! `tantra ask` over ACP: connection selection, persona prefix, embedded round-trip.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use tantra_agent_acp::ClientEvent;
use tantra_agent_llm::ScriptedFakeLlm;
use tantra_app::args::CliArgs;
use tantra_app::ask_acp::{AgentConnection, connect, persona_prompt, select_connection};
use tantra_app::runner::CliError;

#[test]
fn persona_is_prefixed_to_prompt() {
    assert_eq!(persona_prompt(None, "hi"), "hi");
    let p = persona_prompt(Some("quant"), "hi");
    assert!(p.contains("Tantra quant agent"));
    assert!(p.ends_with("\n\nhi"));
}

#[test]
fn no_server_no_provider_is_not_wired() {
    let err = select_connection(&CliArgs::default(), None).unwrap_err();
    assert!(matches!(err, CliError::NotWired(_)));
}

#[test]
fn server_flag_selects_remote() {
    let cli = CliArgs {
        server: Some("ws://127.0.0.1:1".into()),
        ..Default::default()
    };
    let conn = select_connection(&cli, None).unwrap();
    assert!(matches!(conn, AgentConnection::Remote { token: None, .. }));
}

#[test]
fn provider_selects_embedded() {
    let fake = ScriptedFakeLlm::new("m");
    let conn = select_connection(&CliArgs::default(), Some(Arc::new(fake))).unwrap();
    assert!(matches!(conn, AgentConnection::Embedded { .. }));
}

#[tokio::test]
async fn embedded_round_trip_returns_text() {
    let fake = ScriptedFakeLlm::new("m");
    fake.push_text_response("pong");
    let conn = select_connection(&CliArgs::default(), Some(Arc::new(fake))).unwrap();
    let (client, mut events) = connect(&conn, Arc::new(AtomicBool::new(false)))
        .await
        .unwrap();
    client.prompt("ping".to_string()).await.unwrap();
    let mut answer = String::new();
    while let Some(ev) = events.recv().await {
        match ev {
            ClientEvent::Text(t) => answer.push_str(&t),
            ClientEvent::TurnEnded(_) => break,
            ClientEvent::Error(e) => panic!("agent error: {e}"),
            _ => {}
        }
    }
    assert_eq!(answer, "pong");
}
