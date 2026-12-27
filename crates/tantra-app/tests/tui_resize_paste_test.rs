#![cfg(feature = "tui")]

use tantra_app::tui::app::{ActiveTab, TuiApp};

#[test]
fn resize_updates_viewport_and_requests_redraw() {
    let mut app = TuiApp::new();
    assert_eq!(app.viewport_size, (0, 0));
    assert!(!app.needs_redraw);

    app.on_resize(140, 42);
    assert_eq!(app.viewport_size, (140, 42));
    assert!(app.needs_redraw);

    app.needs_redraw = false;
    app.on_resize(80, 24);
    assert_eq!(app.viewport_size, (80, 24));
    assert!(app.needs_redraw);
}

#[test]
fn paste_inserts_into_active_input_buffer() {
    let mut app = TuiApp::new();
    assert!(app.is_input_mode);
    app.on_paste("NIFTY 24000 CE");
    assert_eq!(app.input_buffer, "NIFTY 24000 CE");

    app.on_paste(" hedge");
    assert_eq!(app.input_buffer, "NIFTY 24000 CE hedge");
}

#[test]
fn paste_inserts_into_palette_query_when_palette_open() {
    let mut app = TuiApp::new();
    app.is_input_mode = false;
    app.is_palette_open = true;
    app.palette_query = "/".to_string();
    app.palette_selected = 3;

    app.on_paste("backtest");
    assert_eq!(app.palette_query, "/backtest");
    assert_eq!(app.palette_selected, 0);
    assert!(app.input_buffer.is_empty());
}

#[test]
fn paste_ignored_when_not_in_input_mode_on_other_tabs() {
    let mut app = TuiApp::new();
    app.active_tab = ActiveTab::Algos;
    app.is_input_mode = false;

    app.on_paste("ignored");
    assert!(app.input_buffer.is_empty());
}
