# Repository agent instructions

Internal document revision: rev.2. External document version: 0.2.0. Last edited: 2026-12-22T11:49:03+00:00.

Scope: entire repository.

## Rules

- Preserve Apache-2.0 and upstream provenance. Do not publish private infrastructure, secrets, personal data or private planning records.
- Treat every interface document as hostile. Never add a way for one to run code, reach the network, name a URL to open, or gain authority.
- Keep one compiler for complete and streamed input, and one builder for source and JSON. Checks belong in `Builder`, so neither path can skip them.
- Only `Broker` may create a `Permit`. Do not make it constructible or cloneable.
- Expressions must stay deterministic across platforms. Do not add functions whose results depend on the platform's math library, time, locale or randomness.
- Every new input needs a limit, and every new recursion a bound.
- The core has no third-party crates. Adding one needs a reviewed reason, license and pinned version, plus updates to `docs/INTEGRATIONS.md` and the CI check.
- Distinguish planned from verified behavior in all documentation.

## Checks

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
IUI_FUZZ_CASES=200000 cargo test --release -p interactive-ui-core --test robustness
python3 scripts/check-schema.py
```

After an intended change to output, run `IUI_BLESS=1 cargo test -p interactive-ui-core --test conformance` and review every changed fixture. A change to an existing fixture is a protocol change: update the specification with it.

## Done means

Tests cover accepted and refused cases; the specification, `docs/IMPLEMENTED FEATURES.md`, `docs/PLANNED FEATURES.md` and `docs/CHANGELOGS.md` match the source; CI passes on the exact commit. Use branches and pull requests, and never bypass protections on `main`. Nothing is released or deployed without separate authorization.
