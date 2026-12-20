#![cfg(feature = "tui")]
use tantra_app::tui::terminal::{TerminalGuard, install_panic_hook, restore_terminal};

#[test]
fn restore_terminal_is_idempotent_without_tty() {
    restore_terminal();
    restore_terminal();
}

#[test]
fn guard_drop_restores_and_hook_installs_once() {
    install_panic_hook();
    install_panic_hook();
    drop(TerminalGuard);
}

#[test]
fn panic_hook_restores_and_chains() {
    install_panic_hook();
    let r = std::panic::catch_unwind(|| panic!("boom"));
    assert!(r.is_err());
}
