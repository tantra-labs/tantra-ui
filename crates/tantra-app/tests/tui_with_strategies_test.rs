//! `TuiApp::with_strategies` injects discovered (builtin + manifest) strategies (gap 0011).
#![cfg(feature = "tui")]

use tantra_app::tui::TuiApp;
use tantra_ui_core::strategy::{StrategyDescriptor, StrategySourceKind};

#[test]
fn injected_strategy_is_listed() {
    let custom = StrategyDescriptor::new(
        "manifest_custom",
        "Manifest Custom",
        "0.1.0",
        StrategySourceKind::Manifest,
    );
    let app = TuiApp::with_strategies(vec![custom]);
    assert_eq!(app.algos.len(), 1);
    assert_eq!(app.algos[0].descriptor.id, "manifest_custom");
}

#[test]
fn new_lists_builtins_only() {
    let app = TuiApp::new();
    assert!(!app.algos.is_empty());
    assert!(
        app.algos
            .iter()
            .all(|a| a.descriptor.id != "manifest_custom")
    );
}
