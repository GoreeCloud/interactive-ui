# Competitive objectives

Internal document revision: rev.1. External document version: 0.1.0. Last edited: 2026-12-22T11:51:31+00:00.

InteractiveUI aims to complement existing work where it fits and to do better where it can be measured. No comparison has been run yet, so nothing here claims to be better than another project.

| Project | License | Revision noted | Relevance |
| --- | --- | --- | --- |
| [OpenUI](https://github.com/thesysdev/openui) | MIT | `5ce00c0` | Compact streamed language and web rendering |
| [A2UI](https://github.com/a2ui-project/a2ui) | Apache-2.0 | `e5b34f5` | Declarative interfaces sent by agents |
| [AG-UI](https://github.com/ag-ui-protocol/ag-ui) | MIT | `27bc26f` | Events between agents and applications |

Licenses are as reported by GitHub on 2026-12-22. No code, grammar or documentation from these projects is used here, and their source has not been audited. An audit is needed before building an interoperability profile or reusing anything.

## Objectives to measure

| Objective | Target | Now |
| --- | --- | --- |
| Compile a small interface | Under 10 ms | Measurable with the `timing` example; no published result |
| Apply an input and resolve the view | Under 16 ms | As above; drawing is not included |
| Same result however input is split | Always | Tested on every fixture |
| Crashes on generated hostile input | None | Tested in CI with 500,000 cases per generator |
| Unapproved external effects in tests | None | Tested |
| Tokens for the same interface, compared with others | To be set | Not measured |
