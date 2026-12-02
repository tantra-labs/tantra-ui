# व्यापार・界面 tantra-ui

> *Unified Workstations: WASM/Native Shell Strategy Studio, Screener, Ratatui Terminal UI, CLI binary, and syntax highlighting.*

Trader and quantitative workstation interfaces across terminal and browser.

## Subcrates (4 crates)

- `tantra-ui-core` — Common UI state, theme definitions, chart primitives, syntax highlighting (`highlight`), and view models (`wasm32`-clean)
- `tantra-ui-api-wasm` — WASM bridge bindings for browser workstation integration
- `tantra-tui` — Ratatui-based terminal dashboard with interactive LLM Agent chat & studio tabs
- `tantra-cli` — Command line interface (`tantra` CLI) with one-shot ask, interactive chat, backtest, and `serve`

## LLM provider config (CLI & TUI)

`tantra ask`, `tantra chat` and `tantra tui` read their LLM providers from a `tantra.jsonc`
(project file found by walking up from cwd, merged over `~/.config/tantra/tantra.jsonc`):

```jsonc
{
  "model": "local/qwen3-30b-a3b",
  "provider": {
    "local": {
      "options": { "baseURL": "http://127.0.0.1:8080/v1" },
      "models": { "qwen3-30b-a3b": {} }
    }
  }
}
```

```bash
tantra ask "Explain VWAP vs TWAP"
tantra chat --model local/qwen3-30b-a3b
tantra tui --config ./tantra.jsonc
```

`--model` takes a `provider/model` catalog id; `--config` points at an explicit file. See
`tantra-agent/docs/design/provider-config.md` for the full schema.

## Build & Test

```bash
make prod
make check
make test
```

License: AGPL-3.0.
