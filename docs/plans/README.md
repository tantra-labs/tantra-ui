# Plans Index — `tantra-ui`

Per workspace rule `.agents/rules/gap-tracking.md`:
- Gaps are individual features (`docs/gaps/XXXX-*.md`).
- Plans are collections of gaps (`docs/plans/XXXX-*.md`).
- When implemented, plan documents are cleaned up from `docs/plans/` and recorded in this index.

## Active Plans

| # | Title | Target Scope | Status |
|---|-------|--------------|--------|
| [0002](0002-quantcept-web-ux-reference.md) | UX reference for the `AgentChat` tab, captured from a live product session | `tantra-ui` | Live product UX reference |
| [0007](0007-agent-desk-ui-wiring-and-winning-trade-flow.md) | Agent Desk UI Wiring & Winning-Trade Flow — 14-persona roster + lenses across CLI/TUI/web, and the risk-gated screen → desk → trade-plan → place → monitor → journal journey | `tantra-cli`, `tantra-tui`, `tantra-ui-app` | Proposed — docs/design/plan only; depends on `tantra-agent` plan 0012 (persona roster) and implemented plan 0003 (result blocks) |
| [0013](0013-cli-tui-and-wasm-canonical-v2-api-alignment.md) | CLI, TUI, and WASM Canonical `/api/v2` API Alignment (`C1`–`C12` client commands, canonical IDs, `/acp`, 70-indicator + Black-76 WASM parity) | `tantra-ui-{core,wasm}`, `tantra-app` | Proposed (2026-12-30; root plan `0037`) |

## Implemented Plans

Implemented, retired and superseded plans are not listed here. Their records (closing commits, follow-ups) live in git history: `git log -p -- docs/plans/README.md`. Numbers used so far, never reused: 0001, 0003, 0004, 0005, 0006, 0008, 0009, 0010, 0011, 0012.
