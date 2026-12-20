# 0012 — `tantra-ui-core` duplicates sizing/fee math and lacks WASM/TUI `ResearchDossier` & option-payoff primitives

**Status**: open (narrowed 2026-12-21: `tantra ask` now runs over `AcpClient` (`ask_acp`); narrowed 2026-12-20: sizing/fee delegation, `PayoffCurveGeometry`, `ResearchDossierViewModel`, `tantra dossier list|show`, `/api/v2/stream` dossier feed and the TUI Braille payoff chart + verification-seal table are done. Remaining: TUI SIP fan chart; `tantra-ui-wasm` `marginRequired` JS export. `positionSize` landed 2026-12-21; fees were already exported. The SIP fan chart is blocked on serde derives in `tantra-ledger` `lot_rebalance`, shared with gap 0015.)
**Area**: `tantra-ui-core`, `tantra-ui-charts`, `tantra-ui-wasm`, `tantra-app`
**Plan**: [`0012`](../plans/0012-research-dossier-core-view-models-and-tui-cli-parity.md) (root [`0024`](../../../docs/plans/0024-autonomous-portfolio-aware-verifiable-research-platform.md))

## What's duplicated or missing

1. **Sizing & statutory fee duplication**: `tantra-ui-core` maintains standalone sizing/fee helpers alongside `tantra-core::sizing` and `tantra-market-finance::india::costs` (compounding `gap 0011` purity issues).
2. **No `ResearchDossier` or `PayoffCurveGeometry` primitives**: `tantra-ui-charts` has intraday `LevelLine`/`ZoneBand`/`StopLine` (`gap 0007`), **but lacks option expiry/`T+n` payoff & break-even geometry** and `ResearchDossierViewModel` projections needed by WASM web charts and `tantra-tui`.
3. **TUI/CLI blind to external MCP dossiers**: `tantra-tui` handles ACP `DisplayBlock::View` (`plan 0010`), but does not subscribe to `/api/v2/stream` `research_dossier` updates pushed by external Claude/Gemini MCP sessions. (`tantra ask` now runs over `AcpClient`, `bce38dd`.)

## Why

`tantra-ui-core` helpers predate L0 `FeeSchedulePort` and L0 `ResearchDossier`.

## How to close it

1. Delegate `tantra-ui-core` sizing/fee helpers to `tantra-core::sizing` and `FeeSchedulePort` (`tantra-market-finance`), exposing them through `tantra-ui-wasm`.
2. Add `PayoffCurveGeometry` in `tantra-ui-charts` and `ResearchDossierViewModel` in `tantra-ui-core` (`wasm32-unknown-unknown` clean, zero floats, zero I/O).
3. Render `ResearchDossier` in `tantra-tui` (Braille payoff/SIP fan charts + verification seal table) and `tantra-app` (`tantra ask` on `AcpClient` — done, + `tantra dossier list|show`).
