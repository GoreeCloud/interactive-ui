# Security

Internal document revision: rev.7. External document version: 0.5.0. Last edited: 2027-01-02T08:00:58+00:00.

## Report a problem

Security problems in InteractiveUI go to **GoreeCloud Support**, like those of every GoreeCloud product. Please don't open a public issue.

1. Open the [private form](https://github.com/GoreeCloud/support/security/advisories/new). Only GoreeCloud can read what you write there. You need a GitHub account.
2. Write "InteractiveUI", and the version or the commit.
3. Say what happens and how to make it happen again. Leave out passwords, keys and personal data, yours and those of other people.

Support has no server of its own yet. Until it has, this form on GitHub takes its place.

There is no release yet, so only the latest commit on `main` is maintained.

## What is protected

An interface document is untrusted, including when a trusted model wrote it, because the model may have read hostile text.

| Threat | Control | Tests |
| --- | --- | --- |
| Running code, network or file access | The format cannot express them | `invalid/unknown-*` fixtures |
| Script or link injection | No markup, URL or event-handler properties; unknown properties are refused; compiled JSON escapes `<` | `canonical_json_is_checked_as_strictly_as_source` |
| Effects the user did not approve | Requests are inert; the host's broker needs a registered action, a current grant and, for consequential actions, confirmation in host UI | `tests/broker.rs` |
| Misleading confirmation | Previews use the host's description and show parameters as data | `an_interface_reaches_an_effect_only_through_the_broker` |
| Repeated or changed requests | One permit per instance and sequence; changed repeats refused; unknown outcomes never retried | `tests/broker.rs` |
| Permission withdrawn while waiting | All checks run again on confirmation | `permission_is_checked_again_when_confirming` |
| Exhausting memory or time | Limits on every input and a budget for every evaluation | `extreme_nesting_*`, `evaluation_work_is_bounded` |
| Acting on half-received input | Incomplete interfaces refuse all events | `partial_interfaces_render_but_refuse_events` |
| Script injection in a web page | React draws every value as text; the example runs under a policy without inline script or style | `hostile text stays text`, any policy violation fails the browser tests |
| Code or network use in the Android library | It asks for no permission; links are never opened; text is never treated as markup | CI refuses any permission in the example app |
| An interface imitating the confirmation | The React and Android dialogs are host-owned, modal and outside the interface; Cancel has the focus | `an action runs only after confirming in the app's own dialog`, `anActionRunsOnlyAfterConfirming` |
| Endless or many interfaces in one answer | At most 16 interfaces, each with its own limits; the rest stays text | `tests/reply.rs` |
| Saved input that was changed or belongs elsewhere | Checked as strictly as other input, refused as a whole, and never a source of permission | `conformance/saved-input.json`, `nothing_outside_the_interface_is_saved_or_repeated` |
| Disguised text | Control and directional override characters refused in documents and input | `hidden-direction`, `control-character` fixtures |

## What the host must do

- Draw text as text. Never insert it as HTML. Custom React components must follow this too.
- Allow `'wasm-unsafe-eval'` in a content security policy that restricts scripts. It permits WebAssembly only, not `eval`.
- Show confirmations outside the area an interface can draw in, and make that area recognizable. An interface can still contain misleading *words*.
- Authenticate and authorize again in the service that performs an action. The broker is a gate in the host, not a replacement for server-side checks.
- Give each instance a new identity. The broker's record is in memory and does not survive a restart.
- The guide for a model is advice, not a control. Everything the model writes is checked the same way, whether it followed the guide or not.
- Protect saved input like the conversation it belongs to, and do not grant anything because of what it says. Keep a withdrawn permission withdrawn when the app starts again.
- Keep secrets out of state and out of the documents given to a model.

## Not yet covered

Independent security review, coverage-guided fuzzing, drawing very large interfaces, and signed releases. These are required before a Candidate.
