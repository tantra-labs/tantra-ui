# 0016 — `cargo test -p tantra-ui-core` does not build on its own

**Status**: open (2026-12-21) · **Severity**: low
**Area**: `crates/tantra-ui-core/tests/client_stream_test.rs`

## What's stubbed or hardcoded

The test uses `Uuid::new_v4`, but the `uuid` feature `v4` is only switched on when the whole workspace is built. Building this one package fails.

## How to close it

Use `Uuid::from_u128` with fixed values, or declare `uuid` with `v4` in the crate's `[dev-dependencies]`.

**Verification**: `cargo test -p tantra-ui-core --profile prod`.
