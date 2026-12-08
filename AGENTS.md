# tantra-ui (L5 Face)
Leptos 0.8 WASM Strategy Studio (`tantra-ui-app`), Ratatui TUI (`tantra-tui`), CLI (`tantra-cli`). Keep layout/rendering atoms separate from reactive state signals. Reads `.agents/HANDOFF.md` before work.

## Invariants
- Web crates compile to `wasm32-unknown-unknown`: no OS threads, no blocking fs.
- Zero floats: prices, ratios, returns, metrics use `rust_decimal::Decimal`.
- Talk to the backend only via versioned REST/WS contracts or runtime/ffi calls; never shell out to Python for backtests.
- Tests only in `tests/` (no inline `#[test]`, no `src/tests/`).

## Required skills & rules
- Skills: `simplify`, `code-review` (reviewer pass after non-trivial implementation).
- Rules (auto-load on matching files): build-discipline (`--profile prod`; `trunk build --release --cargo-profile prod`), testing-and-verification, architecture-and-coupling, interface-first-and-modularity, coding-and-ddd; plus gap-tracking/handoff-hygiene when touching `docs/{gaps,plans}` or `.agents/HANDOFF.md`.

## Verify
`make -C tantra-ui check`, `make -C tantra-ui test`, `make -C tantra-ui prod`.
