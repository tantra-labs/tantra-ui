//! Facade of the `tantra-ui` bounded context (Face).
//!
//! Re-exports the member crates and consolidated `tantra_ui_core` submodules
//! under their short names so consumers import the whole workstation context
//! from a single crate (facade-crate convention, root plan 0003 Phase 4 /
//! gap 0007).
//!
//! Note: this facade pulls in the native `tantra-tui`/`tantra-cli` crates and is
//! therefore **not** WASM-targetable; the WASM members keep compiling to
//! `wasm32-unknown-unknown` individually.

pub use tantra_cli as cli;
pub use tantra_tui as tui;
pub use tantra_ui_api_wasm as api_wasm;
pub use tantra_ui_core as core;
pub use tantra_ui_core::assets;
pub use tantra_ui_core::charts;
pub use tantra_ui_core::client;
pub use tantra_ui_core::highlight;
