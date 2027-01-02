# Repository agent instructions

Internal document revision: rev.5. External document version: 0.4.0. Last edited: 2027-01-01T23:28:54+00:00.

Scope: entire repository.

## Rules

- Preserve Apache-2.0 and upstream provenance. Do not publish private infrastructure, secrets, personal data or private planning records.
- Treat every interface document as hostile. Never add a way for one to run code, reach the network, name a URL to open, or gain authority.
- Keep one compiler for complete and streamed input, and one builder for source and JSON. Checks belong in `Builder`, so neither path can skip them.
- Only `Broker` may create a `Permit`. Do not make it constructible or cloneable.
- Expressions must stay deterministic across platforms. Do not add functions whose results depend on the platform's math library, time, locale or randomness.
- Every new input needs a limit, and every new recursion a bound.
- The core has no third-party crates. Adding one needs a reviewed reason, license and pinned version, plus updates to `docs/INTEGRATIONS.md` and the CI check.
- Bindings call `crates/bridge`; do not add rules to them, including in Kotlin. A binding must reproduce the `conformance` fixtures.
- `guide` is generated from the catalog. Describe new components and functions there, never in a separate prompt, and keep it short: every request to a model pays for it.
- Renderers draw text as text, get appearance from a `Theme`, keep confirmation outside the interface, and never rely on color alone.
- Set `PLAYWRIGHT_SKIP_BROWSER_GC=1` when installing browsers on a shared computer. Otherwise Playwright deletes browsers that other projects use.
- Saved input never carries identity, grants or requests. Whatever a running interface can hold must be restorable; the generated tests check that.
- Distinguish planned from verified behavior in all documentation.

## Checks

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
IUI_FUZZ_CASES=200000 cargo test --release -p interactive-ui-core --test robustness
python3 scripts/check-schema.py
npm ci --ignore-scripts && npm run build
npm test -w packages/typescript -w packages/react
npm test -w apps/example
node scripts/build-android.mjs
```

[InteractiveUI for Android](native/android/README.md) lists the Android commands. CI also runs those tests on an emulator, and `scripts/android-ended-app.py` ends the example there and opens it again.

`node test/shots.mjs OUT` in `apps/example` saves screenshots. The Android tests save theirs in `native/android/example/build/shots`. Look at them after any change to how things are drawn.

After an intended change to output, run `IUI_BLESS=1 cargo test -p interactive-ui-core --test conformance` and `IUI_BLESS=1 cargo test -p interactive-ui-cli --test replies`, and review every changed fixture. A change to an existing fixture is a protocol change: update the specification with it.

## Done means

Tests cover accepted and refused cases; the specification, `docs/IMPLEMENTED FEATURES.md`, `docs/PLANNED FEATURES.md` and `docs/CHANGELOGS.md` match the source; CI passes on the exact commit. Use branches and pull requests, and never bypass protections on `main`. Nothing is released or deployed without separate authorization.
