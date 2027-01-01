# Gaps — `tantra-ui`

Every gap filed in this repo, newest last. See
`.agents/rules/gap-tracking.md` for the binding rule.

## Open

| # | Title | Area |
| :--- | :--- | :--- |
| [0018](0018-cli-output-contract-and-offline-gate.md) | CLI `--output`/exit-code contract, `--offline` fixture gate, completions, and shared `DisplayBlock`/`CommandSpec` | `tantra-ui-core`, `tantra-app` |
| [0019](0019-cli-tui-generated-v2-client-orders-margins-and-canonical-ids.md) | Ad-hoc `-EQ` stripping & HTTP calls in `tantra-app`, `tantra ask` off `AcpClient`, and missing CLI/TUI `C1`/`C4`–`C7` broker workflows (plan `0013`, root plan `0037`) | `tantra-app`, `tantra-ui-core` |
| [0020](0020-wasm-full-indicator-black76-and-provenance-contract.md) | `tantra-ui-wasm` exposes only 8 of ~70 indicators and lacks Black-76 exchange-cutoff Greeks & multi-leg payoff bindings (plan `0013`, root plan `0037`) | `tantra-ui-wasm` |
| [0021](0021-cli-tui-universe-sync-script-runner-broker-vault-and-portfolio-import.md) | CLI & TUI lack `universe sync\|import`, `script run\|list`, `broker connect\|test` vault commands, and `portfolio import` (`--broker\|--cas\|--csv`) (root plan `0038`) | `tantra-app`, `tantra-ui-core` |

## Closed

Closed and merged gaps are not listed here. Their records (closing commits, follow-ups) live in git history: `git log -p -- docs/gaps/README.md`. Numbers used so far, never reused: 0001, 0002, 0003, 0004, 0005, 0006, 0007, 0008, 0009, 0010, 0011, 0012, 0013, 0014, 0015, 0016, 0017.
