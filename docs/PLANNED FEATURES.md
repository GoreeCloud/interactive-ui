# Planned features

Internal document revision: rev.5. External document version: 0.4.0. Last edited: 2026-12-23T22:11:41+00:00.

None of these exist yet. Order and gates are in the [roadmap](ROADMAP.md).

| Priority | Capability | Accepted when |
| --- | --- | --- |
| Next | Screen reader and real-device review of the React and Android renderers | Findings recorded and fixed on named devices |
| Next | Component contracts registered from TypeScript and Kotlin | A host component is validated like a standard one |
| Next | Guide measured with several models, including small local ones | Share of answers accepted at the first attempt, per model, from the same questions |
| Next | GoreeCloud AI integration | Text and interface stream together; denied, declined and revoked actions are shown correctly |
| Next | Saving and restoring what a user entered | An Android app shows the same values after the system ends and restarts it |
| Next | Changing a delivered interface | Atomic, revision-checked changes keep unrelated state |
| Then | Repeated components, dates, decimals and localization, including separators in formatted numbers | Specified, bounded and identical on every platform |
| Then | Live data with source and freshness labels | Stale and disconnected states are visible; data is limited to what was consented to |
| Then | Saved tools, export and import | Files contain no grants or credentials; loss is reported |
| Then | Studio, playground and developer documentation | An independent application integrates without help |
| Then | Linux, Windows and Apple renderers | Shared conformance fixtures and real devices |
| Later | Core in [Codi](https://github.com/GoreeCloud/codi) instead of Rust | Codi's gate for shared libraries has passed on Android, web and Linux, and the Codi core reproduces every fixture within the same time limits. Until then Rust remains the only core |
| Later | Consented synchronization through Open Sync | Conflict, revocation and recovery tests |
| Later | A2UI, AG-UI, MCP Apps and OpenUI profiles | Round-trip fixtures with documented loss |
| Later | Optional self-hosted gateway | Identity, limits, health and recovery tests |
