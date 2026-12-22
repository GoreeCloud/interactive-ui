# Implemented features

Internal document revision: rev.2. External document version: 0.1.0. Last edited: 2026-12-22T12:27:32+00:00.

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
| TypeScript SDK | Runs the same core in browsers and Node; reproduces every shared fixture | `packages/typescript/test` |
| React renderer | Draws all standard components; hosts can replace or add components, text and theme | `apps/example/test` |
| GoreeCloud UI theme | Uses the published 1.1.0 classes and tokens, in light and dark | `apps/example/test` |
| Host confirmation | Modal dialog outside the interface, for one request at a time | `apps/example/test` |
| `iui` command | Validate, compile, preview with simulated input, list components | `crates/cli/tests/cli.rs` |

## Supported platforms

Tests run in CI on Linux x86-64 and Arm64, Windows x86-64 and macOS Arm64 with the current Rust, and on Linux with Rust 1.85. The web packages are tested in Node, in Chromium, Firefox and WebKit on Linux, and in Chromium with a phone-sized screen. No real phone or tablet and no Safari on Apple hardware has been tested.

## Limitations

- Every sample passes automated accessibility checks and fits a 320-pixel screen, with and without GoreeCloud UI. Nobody has tested it with a screen reader yet.
- The WebAssembly file is about 430 KiB before compression.
- Custom components can be drawn in React, but their contracts can only be registered from Rust.
- Request history is kept in memory only.
- `step` is advice to the host; values between steps are accepted.
- Decimal numbers use ordinary binary floating point, so amounts of money can round differently from decimal arithmetic.
