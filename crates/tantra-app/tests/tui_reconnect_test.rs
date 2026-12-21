#![cfg(feature = "tui")]

use tantra_app::tui::terminal::{ReconnectAction, reconnect_action};

#[test]
fn reset_spawns_when_idle() {
    assert_eq!(reconnect_action(false), ReconnectAction::Spawn);
}

#[test]
fn reset_ignored_while_in_flight() {
    assert_eq!(reconnect_action(true), ReconnectAction::IgnoreInFlight);
}
