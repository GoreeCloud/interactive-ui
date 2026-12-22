# Integrations

Internal document revision: rev.1. External document version: 0.1.0. Last edited: 2026-12-22T11:51:31+00:00.

**No integration is implemented.** The core runs alone and needs none. This table records where each one belongs so that hosts can plan.

## GoreeCloud platform systems

| System | Boundary in this project | Status |
| --- | --- | --- |
| GoreeCloud UI | Supplies components and design tokens to a renderer; the core contains no styling | Planned with the React renderer |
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
| `python3-jsonschema` from Ubuntu | Schema check in continuous integration only | MIT |

There are no third-party crates. JSON reading is implemented here because the format needs behavior that a general library does not enforce together: refusing duplicate keys, bounding nesting, and keeping integers distinct within the interoperable range. Reconsider this if the format grows or a library is found that covers it.

## Package names

Checked on 2026-12-22. The crate name `iui` and the npm names `iui` and `interactive-ui` belong to others. The crate names `interactive-ui-core` and `interactive-ui-cli` were free and are intended, as are packages under `@goreecloud`. Nothing is published or reserved, and trademarks have not been searched.
