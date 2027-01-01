# Changelogs

Internal document revision: rev.10. External document version: 0.9.0. Last edited: 2027-01-01T23:28:54+00:00.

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
- A guide that teaches a model to write interfaces, and a reader that separates text from interfaces while an answer arrives; in Rust, TypeScript, Kotlin and the `iui` command.
- An example of a whole answer in the Android example.
- Saved input: `save_input` and `restore_input` in Rust, `saveInput` and `restoreInput` in TypeScript and Kotlin, and `iui preview --save` and `--restore`. It holds no identity, grant or request.
- A check that ends the Android example in the background and opens it again, on the emulator in CI.
- Conformance fixtures, generated hostile-input tests and a timing example.
- Continuous integration on Linux (x86-64 and Arm), Windows, macOS, WebAssembly and an Android emulator.
- The repository documentation files that were still missing.
- The official InteractiveUI icon, in both example apps.

### Changed

- `pow` accepts a calculated power such as `years * 12` when it is whole, also when `years` is a `number`. A small local model wrote a correct loan calculator that was refused for this.
- All required properties can be given without a name, because models often write `Select("Size", ["S", "M"], bind: size)`.
- `round` and `format` round as on paper, so 1.005 becomes 1.01.
- A button whose action never arrives becomes readable text instead of making the whole streamed interface unusable.
- The bridge can hold several separate sets of interfaces, and turns an internal failure into an error on native platforms.
- On Android, a small table fills its frame, and the example refuses 32-bit phones, where it would have crashed.
- Progress amounts have at most one decimal and never round up to complete, on Android and the web.
- The Android example shows its restart button and action log only where they apply.
- On Android, pressing a button puts the on-screen keyboard away, which used to cover the result.
- On Android, the success, warning and danger marks grow with large text.
- The Android example keeps what was entered when the phone is turned or changes to dark mode, and also when Android ends the app in the background. A forbidden action stays forbidden then.
- A missing value reports its original cause, such as division by zero.
- Rendered inputs report the type of value they accept, and charts have the role `figure`.

### Earlier

- 2026-12-19: Established the repository, documentation baseline and Apache-2.0 license.
