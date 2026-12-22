# InteractiveUI

Internal document revision: rev.2. External document version: 0.2.0. Last edited: 2026-12-22T11:49:03+00:00.

Open-source, model-agnostic intelligent and generative UI infrastructure for AI agents, applications and services.

**Status: pre-alpha.** The core compiler, runtime and command-line tool work and are tested. There is no graphical renderer, SDK package, AI integration or release yet, and the format can still change.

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

You need Rust 1.85 or later. There are no other dependencies.

```text
cargo run --bin iui -- preview conformance/valid/memory-calculator.iui --set services=60
cargo run --bin iui -- compile conformance/valid/memory-calculator.iui
cargo run --bin iui -- components
cargo test --workspace
```

`iui help` lists every command. The [core crate documentation](crates/core/src/lib.rs) shows how to embed the runtime.

## Contents

| Path | Purpose |
| --- | --- |
| `crates/core` | Compiler, validated document, runtime, action broker and text fallback |
| `crates/cli` | The `iui` command |
| `specification` | [Protocol](specification/protocol-0.1.md), [language](specification/language-0.1.md) and JSON Schema |
| `conformance` | Shared fixtures any implementation can test against |

## Documentation

- [Implemented features](docs/IMPLEMENTED%20FEATURES.md) and [planned features](docs/PLANNED%20FEATURES.md)
- [Roadmap](docs/ROADMAP.md) and [objectives](docs/OBJECTIVES.md)
- [Integrations](docs/INTEGRATIONS.md) and [competitive objectives](docs/COMPETITIVE-OBJECTIVES.md)
- [Security](SECURITY.md), [changes](docs/CHANGELOGS.md) and [guidance for coding agents](AGENTS.md)

No AI provider, hosted service or GoreeCloud account is required. GoreeCloud AI is the first planned consumer.

Apache-2.0. See [LICENSE](LICENSE). The code is original and uses no third-party crates.
