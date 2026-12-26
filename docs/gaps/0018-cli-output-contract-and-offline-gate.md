# 0018 — CLI `--output`/exit-code contract, `--offline` fixture gate, completions, and shared `DisplayBlock`/`CommandSpec`

- **Severity**: low
- **Source**: Remaining R5–R9 items from retired `tantra-ui` plan `0011`

## Gap

1. Offline fixture fallbacks in `tantra-app` (`scan.rs`, `study_loop.rs`, `paper.rs --mode server`) can return fixture data instead of an explicit `Unavailable` error when `--offline` is not passed.
2. CLI lacks a global `--output` format flag, structured `{code, kind, message}` errors with a documented exit-code table, and `completions`/`man` subcommands.
3. `DisplayBlock` rendering (`block_render.rs` vs `result_block.rs`) and slash/clap command tables (`app.rs` vs `args.rs`) are duplicated.

## Exit Criteria

- Fixtures only under explicit `--offline`/`--demo`; missing server config returns an `Unavailable` error.
- Global `--output`, typed `CliError` exit codes, `completions`/`man` subcommands, and shared `block_layout` / `CommandSpec` in `tantra-ui-core`.
