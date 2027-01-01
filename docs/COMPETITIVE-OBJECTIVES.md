# Competitive objectives

Internal document revision: rev.2. External document version: 0.2.0. Last edited: 2027-01-01T23:54:11+00:00.

InteractiveUI aims to complement existing work where it fits and to do better where it can be measured. No comparison has been run yet, so nothing here claims to be better than another project.

| Project | License | Revision noted | Relevance |
| --- | --- | --- | --- |
| [OpenUI](https://github.com/thesysdev/openui) | MIT | `bc6ce32` | Compact streamed language with web rendering; also has Jetpack Compose and SwiftUI libraries in source |
| [A2UI](https://github.com/a2ui-project/a2ui) | Apache-2.0 | `66bb108` | Declarative interfaces sent by agents |
| [AG-UI](https://github.com/ag-ui-protocol/ag-ui) | MIT | `c84d35e` | Events between agents and applications |

The license files and notices in the source were read on 2027-01-01 at these revisions. The code itself was not audited or run. No code, grammar or documentation from these projects is used here.

- **OpenUI:** MIT, Thesys Inc. It also contains material under other licenses, such as Lucide icons (ISC and MIT) and the Inter font.
- **A2UI:** Apache-2.0, with a Google LLC notice in nearly every file. Its TypeScript catalog lists the licenses of what it includes. Reuse must keep the notices and say what was changed.
- **AG-UI:** MIT, but the root license names no copyright holder. Integrations have licenses and holders of their own, such as Apache-2.0 or UPL-1.0. Check each folder before using anything from it.

Before an interoperability profile is built or anything is reused, check the exact files again and audit their code.

## Objectives to measure

| Objective | Target | Now |
| --- | --- | --- |
| Compile a small interface | Under 10 ms | Measurable with the `timing` example; no published result |
| Apply an input and resolve the view | Under 16 ms | As above; drawing is not included |
| Same result however input is split | Always | Tested on every fixture |
| Crashes on generated hostile input | None | Tested in CI with 500,000 cases per generator |
| Unapproved external effects in tests | None | Tested |
| Tokens for the same interface, compared with others | To be set | Not measured |
