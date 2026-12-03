# Plan 0012: Pure WASM `ResearchDossier` View-Models, Payoff Primitives & TUI/CLI Live Dossier Parity

**Status**: In Progress — slices A–C1b implemented (e6a9530, a1344e1, 9d96363, d643e63, 6e79b68); C2, gap 0013 and Braille charts remain
**Date**: 2026-11-28
**Target Scope**: `tantra-ui-core`, `tantra-ui-charts`, `tantra-ui-api-wasm`, `tantra-tui`, `tantra-cli`
**Master Plan**: [`docs/plans/0024-autonomous-portfolio-aware-verifiable-research-platform.md`](../../../docs/plans/0024-autonomous-portfolio-aware-verifiable-research-platform.md)

## 0. Executive Summary & Objective

Retire duplicated sizing and Indian statutory fee math in `tantra-ui-core`, add pure `Decimal` WASM-clean projection view-models (`ResearchDossierViewModel`, `PayoffCurveGeometry`, `ConcentrationDeltaViewModel`, `SipProjectionViewModel`) shared across `tantra-ui-web` WASM and `tantra-tui`, and render live `ResearchDossier` updates in `tantra-tui` (`PaneStack` + `Research` tab) and `tantra-cli` (`tantra ask` over ACP + `tantra dossier show`).

## 1. Context & Gaps Covered

- [`docs/gaps/0012-deduplicate-ui-core-sizing-fees-and-add-dossier-primitives.md`](../gaps/0012-deduplicate-ui-core-sizing-fees-and-add-dossier-primitives.md)

## 2. Component Specifications & Phases

1. **De-duplication (`tantra-ui-core` + `tantra-ui-api-wasm`)**:
   - Remove local sizing and statutory charge implementations in `tantra-ui-core`, delegating directly to `tantra_core::sizing` and `tantra_market_finance` (`FeeSchedulePort`), and expose WASM bindings in `tantra-ui-api-wasm` (supporting `tantra-ui-web` gap `0002` / `0090` consolidation).
2. **Dossier View-Models & Chart Geometry (`tantra-ui-core` + `tantra-ui-charts`)**:
   - Add pure `Decimal` `ResearchDossierViewModel` projecting `CapitalDeployment`, `OptionsSuitability`, and `RecurringSavingsPlan` dossiers into formatted metric grids, before/after weight bars, `PayoffCurveGeometry` (`tantra-ui-charts` piecewise payoff + break-even markers + `1σ` cone), and 24-month SIP cashflow tables (`wasm32-unknown-unknown` clean).
3. **TUI & CLI Parity (`tantra-tui` + `tantra-cli`)**:
   - Subscribe `tantra-tui` to `/api/v2/stream` `research_dossier` events so external Claude/Gemini MCP runs and in-process ACP runs populate the TUI Research/Right Pane identically; migrate `tantra ask` onto `AcpClient` (`tantra-agent` plan `0019` remaining item).
