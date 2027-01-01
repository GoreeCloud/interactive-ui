# InteractiveUI

<img src="apps/example/src/icon.svg" width="96" alt="">

Internal document revision: rev.7. External document version: 0.6.0. Last edited: 2027-01-01T23:28:54+00:00.

Open-source, model-agnostic intelligent and generative UI infrastructure for AI agents, applications and services.

**Status: pre-alpha.** The compiler, runtime, command-line tool, and renderers for the web and Android work and are tested. GoreeCloud AI for Android can show interfaces in its answers when its user turns that on. There is no published package or release yet, and the format can still change.

An interface is described as data, checked completely, and drawn by the host application with its own components. It can calculate locally and react to input without another model request. It cannot run code or reach the network, and it can only *ask* the host for anything outside itself.

```text
interface MemoryCalculator version "0.1" {
  state { services: integer = 12; memoryPerService: integer = 384; capacity: integer = 16 }
  computed { required = services * memoryPerService / 1024 + 2 }
  view {
    Metric("Required memory", required, unit: "GiB")
    Slider("Services", bind: services, min: 1, max: 80)
    When(required > capacity) { Warning("Memory capacity exceeded") }
  }
}
```

## Try it

The command needs Rust 1.85 or later and nothing else.

```text
cargo run --bin iui -- preview conformance/valid/memory-calculator.iui --set services=60
cargo run --bin iui -- preview conformance/valid/memory-calculator.iui --set services=60 --save
cargo run --bin iui -- compile conformance/valid/memory-calculator.iui
cargo run --bin iui -- guide
cargo run --bin iui -- reply conformance/replies/loan.md
cargo run --bin iui -- components
cargo test --workspace
```

`--save` prints what was entered, and `--restore` puts it back. `iui guide` prints instructions for an AI model: about 1,000 tokens that go in its system prompt. `iui reply` checks what the model answered. `iui help` lists every command. The [core crate documentation](crates/core/src/lib.rs) shows how to embed the runtime in Rust.

For the web, you also need Node 22 or later:

```text
rustup target add wasm32-unknown-unknown
npm ci --ignore-scripts
npm run build
npm start -w apps/example
```

Then open http://127.0.0.1:4173. The example is an ordinary app: it uses no AI, account or outside service. See the [TypeScript](packages/typescript/README.md) and [React](packages/react/README.md) packages to use them in your own.

For Android, see [InteractiveUI for Android](native/android/README.md).

## Contents

| Path | Purpose |
| --- | --- |
| `crates/core` | Compiler, validated document, runtime, action broker and text fallback |
| `crates/cli` | The `iui` command |
| `crates/bridge` | JSON commands for other languages, built as WebAssembly or a native library |
| `packages/typescript` | SDK for browsers and Node |
| `packages/react` | Renderer with a GoreeCloud UI theme |
| `apps/example` | Independent host app, also used for browser tests |
| `native/android` | Kotlin library, Jetpack Compose renderer and example app |
| `specification` | [Protocol](specification/protocol-0.1.md), [language](specification/language-0.1.md) and JSON Schema |
| `conformance` | Shared fixtures any implementation can test against, including whole answers in `replies` and saved input |

## Documentation

- [Implemented features](docs/IMPLEMENTED%20FEATURES.md) and [planned features](docs/PLANNED%20FEATURES.md)
- [Roadmap](docs/ROADMAP.md) and [objectives](docs/OBJECTIVES.md)
- [Integrations](docs/INTEGRATIONS.md) and [competitive objectives](docs/COMPETITIVE-OBJECTIVES.md)
- [Security](SECURITY.md), [changes](docs/CHANGELOGS.md) and [guidance for coding agents](AGENTS.md)

No AI provider, hosted service or GoreeCloud account is required. GoreeCloud AI for Android is the first consumer.

Apache-2.0. See [LICENSE](LICENSE). The icon comes from [brand-assets](https://github.com/GoreeCloud/brand-assets/tree/main/products/interactive-ui) and is not covered by that license. The code is original. The runtime has no third-party dependencies; [integrations](docs/INTEGRATIONS.md) lists what the web and Android packages and the tests use.
