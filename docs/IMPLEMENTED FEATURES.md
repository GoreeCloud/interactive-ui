# Implemented features

Internal document revision: rev.10. External document version: 0.9.0. Last edited: 2027-01-01T23:28:54+00:00.

Everything here is in source and covered by automated tests. Nothing is released, packaged or deployed.

| Capability | What it does | Evidence |
| --- | --- | --- |
| Authoring language | Compact text compiled to a validated document, with line and column in every error | `conformance/` |
| Canonical JSON | Strict, deterministic interchange form that reads back to the same document | `tests/conformance.rs` |
| Streaming | Components appear when complete; the result never depends on how input is split | `tests/streaming.rs` |
| Smart Recovery | Unsupported or flawed components become readable text; the last valid interface survives errors | `tests/runtime.rs`, `tests/streaming.rs` |
| Instant Compute | State, calculated values, conditions and local actions without a model request | `tests/runtime.rs` |
| Saved input | What a user entered, as text to keep and put back; checked again, all or nothing, and without permissions | `conformance/saved-input.json`, `tests/saved_input.rs`, `scripts/android-ended-app.py` |
| Component catalog | 20 components with typed properties and accessibility roles; hosts can add or withdraw them | `tests/runtime.rs` |
| Action broker | Default-deny grants, confirmation, revocation, single use and receipts for external actions | `tests/broker.rs` |
| Action Preview | Host-described preview kept separate from execution | `tests/broker.rs` |
| Text fallback | Plain-text form of any interface | `conformance/valid/*.txt` |
| Guide for models | Instructions generated from the components and actions a host allows, for any model's system prompt | `tests/guide.rs` |
| Reading answers | Separates text from interfaces while an answer arrives, the same way on every platform | `conformance/replies/` |
| TypeScript SDK | Runs the same core in browsers and Node; reproduces every shared fixture | `packages/typescript/test` |
| React renderer | Draws all standard components; hosts can replace or add components, text and theme | `apps/example/test` |
| GoreeCloud UI theme | Uses the published 1.1.0 classes and tokens, in light and dark | `apps/example/test` |
| Host confirmation | Modal dialog outside the interface, for one request at a time | `apps/example/test` |
| Kotlin library | Runs the same core on Android, from any thread; reproduces every shared fixture | `native/android/interactive-ui` |
| Compose renderer | Draws all standard components in the host's Material 3 theme; hosts can replace or add components, text and colors | `native/android/example` |
| `iui` command | Validate, compile, preview with simulated input, save and restore that input, list components, print the guide, check a whole answer | `crates/cli/tests/cli.rs` |

## Supported platforms

Tests run in CI on Linux x86-64 and Arm64, Windows x86-64 and macOS Arm64 with the current Rust, and on Linux with Rust 1.85. The web packages are tested in Node, in Chromium, Firefox and WebKit on Linux, and in Chromium with a phone-sized screen. The Android library and example are tested on the build computer and on an Android 16 emulator with 16 KiB memory pages. They include code for Arm64 and x86-64. The founder opened the example on a real phone on 2026-12-23: six samples were drawn, a slider worked and the results were right. On the same day the assistant used it on a OnePlus N200 with Android 17: typing, choosing from a list, streaming, dark mode, and an action that was declined, confirmed and forbidden all worked. TalkBack, tablets and Safari on Apple hardware have not been tested on real devices.

## Limitations

- On the web, every sample passes automated accessibility checks and fits a 320-pixel screen, with and without GoreeCloud UI. On Android, every sample passes the automated checks of the Accessibility Test Framework. Nobody has tested either with a screen reader yet.
- The guide has had one small trial with live models, on 2026-12-23: 20 everyday questions through GoreeCloud AI, one run each. Solar Mini 4.5 wrote most answers, Muse Ember 1.1 two and Claude Haiku 5.5 one. At first 5 of 15 answers were cut off by a limit of 4,096 output tokens, because the models think first; with 12,000, all five repeats were complete. All 11 tools are usable and four questions rightly got only text. On 2026-12-26 two small models ran on a laptop with llama.cpp, four questions each, one run. Qwen3 4B, without thinking, chose well: two tools with correct formulas, one of which needed a fix in this language, and plain text for the capital of France, but it only asked back about a space heater. Qwen2.5 1.5B is too small: it wrote a tool for all four, one could not be read, and the loan and heater amounts were wrong. Do not give the guide to models of that size. The answers in `conformance/replies` were written by Claude, which also worked on the code.
- The WebAssembly file is about 490 KiB before compression.
- Custom components can be drawn in React and Compose, but their contracts can only be registered from Rust.
- A host must ask for saved input and keep it; nothing is stored by itself. The Android example does this, and the web example does not. GoreeCloud AI does not use it yet.
- `format` gives plain digits, so 5900.74 can stand beside 5,900.74 on one screen.
- The Android library is built for 64-bit phones only. An app that uses it should limit itself to those types.
- Request history is kept in memory only.
- `step` is advice to the host; values between steps are accepted.
- Decimal numbers use ordinary binary floating point. `round` and `format` correct for this, but long sums of money can still differ from decimal arithmetic in the last digit.
