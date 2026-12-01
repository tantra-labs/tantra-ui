# 0013 — `tantra serve` cannot enable the order approval queue

**Status**: open
**Area**: `crates/tantra-cli` (`args.rs` `ServeArgs`, `runner.rs` `run_serve`)
**Provider**: `tantra-runtime` `ServeConfig::orders.approval_queue_size` (added 2026-12-01)
**Consumer**: `tantra-ui-web` gap 0088 ("Stage basket for approval" in the Research dossier view)

## What's missing

The runtime can hold `POST /orders` placements and `POST /orders/basket` stagings in its
approval queue (`ServeConfig.orders.approval_queue_size`), but `tantra serve` has no flag to set
it, so `run_serve` always leaves it off. With the queue off, the web "Stage basket for approval"
button gets `503 service_unavailable` and stages nothing.

## Why

The queue was only ever enabled in runtime tests (`AppState::with_approval_queue`).

## How to close it

Add `--approval-queue <N>` to `ServeArgs` (1..=10000, off when absent) and set
`config.orders.approval_queue_size = args.approval_queue` in `run_serve`. Note that turning it on
holds every placement for operator approval, not just baskets.
