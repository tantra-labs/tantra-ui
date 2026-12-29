# `tantra-ui` — Handoff (L5)

**Status** (2026-12-29): `main`; `local_runtime_egress` helper and TUI session status line (plan 0028 Phase E, `7dae5ac`); Pine visual primitives and `ColorSpec` in `OverlayScene` (`414fce9`); `tantra ask` wired to named universes and rebalance cadence (`3413184`). `tantra serve` accepts `--approval-ttl-minutes` and `--order-retention-days`.

## Phase / Slice Status
Open docs:
- **Gap 0018** (`docs/gaps/`): CLI `--output`/exit-code contract, `--offline` fixture gate, completions, shared `DisplayBlock`/`CommandSpec` (low severity).
- **Plan 0007**: Agent Desk UI wiring and winning-trade flow (`--persona`/`--lens`, `/desk`/`/trade`); design only, depends on `tantra-agent` plan 0012 (persona roster).
- **Plan 0002**: reference doc for the AgentChat UX (no work, read when building AgentChat/Ask).

Open follow-ups (no doc): `tantra ask` on `AcpClient` (agent plan 0019 Phase 3 remainder; `runner.rs::run_ask` is still keyword matching); TUI live-feed task draining an `EventStream` into `TuiApp::publish`; swap seeded EE+ fixtures for live `GET /level-map/{date}` / `/signals/{date}` when upstream lands; Braille payoff/SIP charts (text renderer only).

Done (git history): jobs runtime CLI, T10 reports/views/panels, EE+ Studio view-model `tantra-ui-core/src/ee.rs` (web, TUI, `tantra elephant`), paper WASM session + golden parity (`paper_golden.json`), dynamic TUI panes and agent turns over ACP (`86d35ee`), dossier sizing/fees via core ports (`e6a9530`, `a1344e1`), `tantra serve`.

## Decisions & Discoveries
- `tantra-runtime-*` path deps are CLI-binary-only; they must never leak into WASM crates.
- Job-run registry order: claim, pool dispatch, release_lease, record_usage, advance cron cursor. All timestamps are explicit `DateTime<Utc>` from the caller.
- `cargo test --workspace` can OOM linking the `tantra-ui` facade under prod LTO: run per crate or `--exclude tantra-ui`.
- Cash-equity ids are series-free (root plan 0033); `tantra-ui-web` matches ids through `canonicalInstrumentKey`.

## Immediate Next Step
- `tantra ask` on `AcpClient`, then gap 0018; plan 0007 once agent plan 0012 lands.

## Operating Invariants
- WASM crates (`ui-core`, `ui-assets`, `ui-charts`, `ui-client`, `ui-api-wasm`, `ui-app`) compile to `wasm32-unknown-unknown`: no tokio, no blocking fs.
- Zero floats (`rust_decimal::Decimal`); tests only in `<crate>/tests/`; edition 2024, AGPL-3.0.
- Gate: `make -C tantra-ui check|test|prod` (`--profile prod`).
