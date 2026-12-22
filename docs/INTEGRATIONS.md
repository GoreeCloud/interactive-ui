# Integrations

Internal document revision: rev.2. External document version: 0.1.0. Last edited: 2026-12-22T12:27:32+00:00.

The core runs alone and needs no integration. Only the GoreeCloud UI theme exists. This table records where each integration belongs so that hosts can plan.

## GoreeCloud platform systems

| System | Boundary in this project | Status |
| --- | --- | --- |
| GoreeCloud UI | Supplies classes and design tokens to a renderer; the core contains no styling | Theme for the published [1.1.0 release](https://github.com/GoreeCloud/gc-ui/releases/tag/v1.1.0) in the React package, tested in browsers. GoreeCloud UI has not reviewed it |
| GoreeCloud Mesh | Can offer external actions through a broker executor | Planned |
| GoreeCloud Identity | Decides who may receive a grant; services verify it again | Planned; grants are currently created by the host |
| Open Sync | Can carry saved interfaces and state with consent | Planned |
| Wardveil | Can receive denied and failed action events | Planned |
| GoreeShield | Decides which data a host may bind and keep | Planned; the core sends and stores nothing |

GoreeCloud AI is the first planned consumer.

## Third-party components

| Component | Use | License |
| --- | --- | --- |
| Rust standard library | Language runtime | MIT or Apache-2.0 |
| `actions/checkout` 7.0.1, pinned by commit | Continuous integration only | MIT |
| React and React DOM 19 | The React package needs them from the host; the example includes them | MIT |
| `@goreecloud/ui` 1.1.0, pinned by hash | Example app and tests | MIT |
| TypeScript, esbuild, Playwright | Building and testing | Apache-2.0, MIT, Apache-2.0 |
| `@axe-core/playwright` | Accessibility tests only; not distributed | MPL-2.0 |
| `python3-jsonschema` from Ubuntu | Schema check in continuous integration only | MIT |

There are no third-party crates. JSON reading is implemented here because the format needs behavior that a general library does not enforce together: refusing duplicate keys, bounding nesting, and keeping integers distinct within the interoperable range. Reconsider this if the format grows or a library is found that covers it.

## Package names

Checked on 2026-12-22. The crate name `iui` and the npm names `iui` and `interactive-ui` belong to others. The crate names `interactive-ui-core` and `interactive-ui-cli` were free and are intended, as are packages under `@goreecloud`. Nothing is published or reserved, and trademarks have not been searched.
