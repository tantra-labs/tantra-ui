//! Research feed: frame parsing, pane identity and rendering.
#![cfg(feature = "tui")]

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tantra_app::tui::pane::{Pane, PaneBody, PaneStack};
use tantra_app::tui::research_feed::{ResearchUpdate, parse_research_event, subscribe_frame};
use tantra_app::tui::{AgentRole, TuiApp, draw};

fn update(id: &str, line: &str) -> ResearchUpdate {
    ResearchUpdate {
        dossier_id: id.into(),
        title: format!("Research · {id}"),
        lines: vec![line.into()],
        vm: None,
    }
}

#[test]
fn parses_valid_event() {
    let f = r#"{"type":"event","channel":"research","data":{"dossier_id":"d1","event":"research_dossier_updated"}}"#;
    assert_eq!(parse_research_event(f).as_deref(), Some("d1"));
}

#[test]
fn rejects_other_frames() {
    for f in [
        r#"{"type":"event","channel":"ticks","data":{"dossier_id":"d1"}}"#,
        r#"{"type":"ack","channel":"research"}"#,
        r#"{"type":"pong"}"#,
        "not json",
        r#"{"type":"event","channel":"research","data":{}}"#,
    ] {
        assert_eq!(parse_research_event(f), None, "{f}");
    }
}

#[test]
fn subscribe_frame_round_trips() {
    let v: serde_json::Value = serde_json::from_str(&subscribe_frame()).unwrap();
    assert_eq!(v["op"], "subscribe");
    assert_eq!(v["channel"], "research");
}

fn pane(id: &str) -> Pane {
    Pane::new(
        format!("R {id}"),
        PaneBody::Research {
            dossier_id: id.into(),
            lines: vec![],
            vm: None,
        },
    )
}

#[test]
fn research_identity_by_dossier_id() {
    let mut s = PaneStack::default();
    s.open(pane("a"));
    s.open(pane("a"));
    assert_eq!(s.titles().len(), 1);
    s.open(pane("b"));
    assert_eq!(s.titles().len(), 2);
}

#[test]
fn apply_update_activates_and_renders() {
    let mut app = TuiApp::new();
    app.apply_research_update(update("d9", "dossier-line-xyz"));
    assert_eq!(app.panes.active().unwrap().title, "Research · d9");
    let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| draw(f, &app)).unwrap();
    let buf = terminal.backend().buffer().clone();
    let text: String = (0..40)
        .map(|y| (0..120).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("dossier-line-xyz"));
}

#[test]
fn apply_error_pushes_system_message() {
    let mut app = TuiApp::new();
    app.apply_research_error("boom".into());
    let m = app.chat.messages.last().unwrap();
    assert_eq!(m.role, AgentRole::System);
    assert!(m.text.contains("Research feed: boom"));
}

#[test]
fn update_to_open_dossier_keeps_user_focus() {
    let mut app = TuiApp::new();
    app.apply_research_update(update("d1", "first"));
    app.panes
        .open(Pane::new("Notes", PaneBody::Info { lines: vec![] }));
    app.apply_research_update(update("d1", "second"));

    let active = app.panes.active().map(|p| p.title.clone());
    assert_eq!(active.as_deref(), Some("Notes"));
    app.panes.prev();
    match app.panes.active().map(|p| &p.body) {
        Some(PaneBody::Research { lines, .. }) => assert_eq!(lines, &vec!["second".to_string()]),
        other => panic!("expected the refreshed research pane, got {other:?}"),
    }
}

#[test]
fn new_dossier_takes_focus() {
    let mut app = TuiApp::new();
    app.panes
        .open(Pane::new("Notes", PaneBody::Info { lines: vec![] }));
    app.apply_research_update(update("d2", "x"));
    let active = app.panes.active().map(|p| p.title.clone());
    assert_eq!(active.as_deref(), Some("Research · d2"));
}
