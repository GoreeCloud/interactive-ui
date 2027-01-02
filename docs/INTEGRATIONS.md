# Integrations

Internal document revision: rev.4. External document version: 0.3.0. Last edited: 2027-01-01T23:54:11+00:00.

The core runs alone and needs no integration. The GoreeCloud UI theme and the use in GoreeCloud AI exist. This table records where each integration belongs so that hosts can plan.

## GoreeCloud platform systems

| System | Boundary in this project | Status |
| --- | --- | --- |
| GoreeCloud UI | Supplies classes and design tokens to a renderer; the core contains no styling | Theme for the published [1.1.0 release](https://github.com/GoreeCloud/gc-ui/releases/tag/v1.1.0) in the React package, tested in browsers. The Android example uses the GoreeCloud UI Android theme at a pinned revision. GoreeCloud UI has not reviewed either |
| GoreeCloud Mesh | Can offer external actions through a broker executor | Planned |
| GoreeCloud Identity | Decides who may receive a grant; services verify it again | Planned; grants are currently created by the host |
| Open Sync | Can carry saved interfaces and state with consent | Planned |
| Wardveil | Can receive denied and failed action events | Planned |
| GoreeShield | Decides which data a host may bind and keep | Planned; the core sends and stores nothing |

GoreeCloud AI for Android is the first consumer. It builds the Kotlin library and Compose renderer from this repository and shows interfaces in answers since [its PR #140](https://github.com/GoreeCloud/ai/pull/140). Its user must turn that on, and it registers no outside action. It does not use saved input yet.

## Third-party components

| Component | Use | License |
| --- | --- | --- |
| Rust standard library | Language runtime | MIT or Apache-2.0 |
| `actions/checkout` 7.0.1, pinned by commit | Continuous integration only | MIT |
| React and React DOM 19 | The React package needs them from the host; the example includes them | MIT |
| `@goreecloud/ui` 1.1.0, pinned by hash | Example app and tests | MIT |
| TypeScript, esbuild, Playwright | Building and testing | Apache-2.0, MIT, Apache-2.0 |
| `@axe-core/playwright` | Accessibility tests only; not distributed | MPL-2.0 |
| AndroidX Compose 1.13.0 and Material 3 1.5.0 | Android renderer; the Kotlin library alone needs neither | Apache-2.0 |
| Kotlin 2.4.21, Android Gradle Plugin 9.2.0, Android NDK | Building for Android; the Kotlin standard library is included in apps | Apache-2.0; the NDK has its own terms |
| Robolectric 4.18.1, JUnit 4, AndroidX Test, `org.json` | Android tests only; not distributed. On a device, `org.json` is part of Android | MIT, EPL-1.0, Apache-2.0, public domain |
| `python3-jsonschema` from Ubuntu | Schema check in continuous integration only | MIT |

There are no third-party crates. JSON reading is implemented here because the format needs behavior that a general library does not enforce together: refusing duplicate keys, bounding nesting, and keeping integers distinct within the interoperable range. Reconsider this if the format grows or a library is found that covers it.

## Package names

Checked on 2026-12-22. The crate name `iui` and the npm names `iui` and `interactive-ui` belong to others. The crate names `interactive-ui-core` and `interactive-ui-cli` were free and are intended, as are packages under `@goreecloud`. Nothing is published or reserved. On 2027-01-01 the two crate names, `interactive-ui` on crates.io and PyPI, and `@goreecloud/interactive-ui` were still free.

A first web search for trademarks on the same day found no registration of InteractiveUI or Interactive UI for software. The words describe what the product does, and many repositories and samples use them, so the name is hard to confuse but also hard to protect. IUI MOBILE is registered in the United States (4814980) for architecture and engineering software; the page that was read does not show whether it is still maintained. This concerns the short command name `iui`. The search was not exhaustive and is not legal advice. Search the official registers before a public release.
