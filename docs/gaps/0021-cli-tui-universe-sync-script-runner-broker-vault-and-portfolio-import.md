# 0021 — CLI & TUI lack `universe sync|import`, `script run|list`, `broker connect|test` vault commands, and `portfolio import` (`--broker|--cas|--csv`)

**Status**: open (2027-01-01)  
**Plan**: root [`0038`](../../../docs/plans/0038-research-workbench-dynamic-ui-and-broker-bridge.md)

## What's stubbed or hardcoded

1. **No CLI/TUI universe management**: `tantra-cli` and `tantra-tui` cannot trigger `POST /api/v2/universes/sync` (`niftyindices.com` Strategy/Broad/Sector/Thematic indices) or `POST /api/v2/universes/import` (custom CSV/URL) or inspect data freshness lag (`runtime 0082`).
2. **No CLI/TUI extension script runner or dip-deployment commands**: Researchers using the terminal cannot list/execute `@tantra.extension` scripts via `/api/v2/extensions` (`runtime 0083`) and render returned `ArtifactBlock`s (`DisplayBlock` tables/metrics/proposals) in CLI/Ratatui.
3. **No CLI/TUI credential vault or external portfolio import commands**: Terminal users cannot interactively store/test encrypted broker credentials (`PUT /api/v2/brokers/{broker}/credentials`) or import portfolios/FIFO tax lots from connected brokers, CDSL/NSDL CAS files, or broker CSVs (`POST /api/v2/portfolios/{id}/import/{preview,commit}`).

## Why

`tantra-ui` CLI/TUI commands (`plan 0013`) were scoped before the Plane 1–4 research workbench, vault, and portfolio import endpoints (`root plan 0038`) were added.

## How to close it

1. Add `tantra universe list|show|sync|import` and freshness status commands to `tantra-app` over the generated `/api/v2` Rust client.
2. Add `tantra script list|run` rendering `ArtifactBlock` outputs via `tantra-ui-core::DisplayBlock` (and interactive TUI panes) with optional `--stage-basket` approval handoff.
3. Add `tantra broker list|connect|test|disconnect` (reading secrets from TTY prompt / `--secret-file`, never CLI argv flags) and `tantra portfolio import --broker|--cas|--csv [--tradebook] [--commit]`, covered by offline integration tests in `crates/tantra-app/tests/`.
