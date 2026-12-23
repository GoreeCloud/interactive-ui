# Changelogs

Internal document revision: rev.4. External document version: 0.3.0. Last edited: 2026-12-23T18:46:31+00:00.

Nothing has been released.

## Unreleased

### Added

- Draft protocol 0.1 with JSON Schema, and draft authoring language 0.1.
- `interactive-ui-core`: resumable compiler, canonical JSON, component catalog, bounded expressions, reactive state, action broker and plain-text fallback.
- `iui` command: validate, compile, preview and list components.
- `interactive-ui-bridge`: JSON commands over the core, built as WebAssembly with no imports.
- `@goreecloud/interactive-ui`: TypeScript SDK for browsers and Node, with streaming, snapshots and an action host.
- `@goreecloud/interactive-ui-react`: renderer for all standard components, confirmation dialog and GoreeCloud UI 1.1 theme.
- An independent example app with browser and accessibility tests.
- InteractiveUI for Android: Kotlin library over the same core, Jetpack Compose renderer, confirmation dialog and an example app with the GoreeCloud UI theme.
- Conformance fixtures, generated hostile-input tests and a timing example.
- Continuous integration on Linux (x86-64 and Arm), Windows, macOS, WebAssembly and an Android emulator.
- The repository documentation files that were still missing.
- The official InteractiveUI icon, in both example apps.

### Changed

- A button whose action never arrives becomes readable text instead of making the whole streamed interface unusable.
- The bridge can hold several separate sets of interfaces, and turns an internal failure into an error on native platforms.
- A missing value reports its original cause, such as division by zero.
- Rendered inputs report the type of value they accept, and charts have the role `figure`.

### Earlier

- 2026-12-19: Established the repository, documentation baseline and Apache-2.0 license.
