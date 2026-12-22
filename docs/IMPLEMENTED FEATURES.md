# Implemented features

Internal document revision: rev.1. External document version: 0.1.0. Last edited: 2026-12-22T11:51:31+00:00.

Everything here is in source and covered by automated tests. Nothing is released, packaged or deployed.

| Capability | What it does | Evidence |
| --- | --- | --- |
| Authoring language | Compact text compiled to a validated document, with line and column in every error | `conformance/` |
| Canonical JSON | Strict, deterministic interchange form that reads back to the same document | `tests/conformance.rs` |
| Streaming | Components appear when complete; the result never depends on how input is split | `tests/streaming.rs` |
| Smart Recovery | Unsupported or flawed components become readable text; the last valid interface survives errors | `tests/runtime.rs`, `tests/streaming.rs` |
| Instant Compute | State, calculated values, conditions and local actions without a model request | `tests/runtime.rs` |
| Component catalog | 20 components with typed properties and accessibility roles; hosts can add or withdraw them | `tests/runtime.rs` |
| Action broker | Default-deny grants, confirmation, revocation, single use and receipts for external actions | `tests/broker.rs` |
| Action Preview | Host-described preview kept separate from execution | `tests/broker.rs` |
| Text fallback | Plain-text form of any interface | `conformance/valid/*.txt` |
| `iui` command | Validate, compile, preview with simulated input, list components | `crates/cli/tests/cli.rs` |

## Supported platforms

Tests run in CI on Linux x86-64 and Arm64, Windows x86-64 and macOS Arm64 with the current Rust, and on Linux with Rust 1.85. The core also builds for `wasm32-unknown-unknown`; it has not been run in a browser. No mobile platform is tested.

## Limitations

- There is no graphical renderer. Components declare a role and label, but no rendered interface has been tested with assistive technology.
- Request history is kept in memory only.
- `step` is advice to the host; values between steps are accepted.
- Decimal numbers use ordinary binary floating point, so amounts of money can round differently from decimal arithmetic.
