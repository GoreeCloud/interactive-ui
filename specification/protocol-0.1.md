# InteractiveUI protocol 0.1

Internal document revision: rev.1. External document version: 0.1.0. Last edited: 2026-12-22T11:49:03+00:00.

**Status: draft, implemented by `interactive-ui-core` 0.1.0-alpha.1.** It can change without notice before a Beta release.

This document defines the canonical interchange form of an interface, how a host runs it, and how it may ask for external effects. The [authoring language](language-0.1.md) is a compact way to write the same thing. "Must" marks a requirement for a conforming implementation.

## 1. Trust

- A document is untrusted data, whoever or whatever produced it.
- A document cannot run code, open a URL, read a file, use the network, or see host data the host did not place in it. The format has no way to express these.
- A document carries no authority. Nothing in it can grant permission, waive a confirmation or identify itself as the host.
- The host owns appearance, identity, authorization and confirmation.

## 2. Document

Canonical form is one JSON object. [The JSON Schema](schemas/document-0.1.schema.json) gives its structure; this document gives its meaning.

| Member | Meaning |
| --- | --- |
| `interactiveui` | Protocol version. Must be `"0.1"`; any other value must be refused. |
| `name`, `version` | The author's name and version for this interface. |
| `state` | Variables with a `type` and an `initial` value. |
| `computed` | Values calculated from state and *earlier* computed values, so cycles cannot be written. |
| `view` | Components, in order. |
| `actions` | Named lists of statements that components can trigger. |

A reader must refuse duplicate object keys, unknown members, integers beyond ±(2^53 − 1), and anything over its limits. Members are written in the order shown in the schema and property names in alphabetical order, so equal documents have identical bytes.

An integer literal is written without a decimal point and a number with one (`2` and `2.0`). Tools that rewrite JSON may lose this difference. It only matters where an integer is required, and an integer is accepted wherever a number is.

## 3. Values and expressions

Types are `boolean`, `integer`, `number` (finite IEEE 754 double), `string` and `list`. A list holds single values or rows of single values. Integers widen to numbers; nothing narrows implicitly.

| Form | Meaning |
| --- | --- |
| `{"value": v}` | A literal |
| `{"ref": name}` | A state variable or computed value |
| `{"list": [e, ...]}` | A list with calculated items |
| `{"op": name, "args": [...]}` | `neg not if or and eq ne lt le gt ge add sub mul div rem` |
| `{"call": name, "args": [...]}` | One of the functions in the [language reference](language-0.1.md#functions) |

Evaluation is pure, deterministic and bounded. Only operations with exactly specified results are offered, so every platform calculates the same values. `div` always gives a number. Overflow, division by zero and an exhausted budget are errors, never infinity, NaN or a wrapped value.

An expression that fails makes only its own property *unavailable*, with a reason. A failed condition shows neither branch. A failed `disabled` disables.

## 4. Components

Each component has an `id`, a `component` type and `props`. The host's catalog defines which types exist, their properties, accessibility role, and whether they take `children`, `bind` to a state variable or trigger an `action`. A document that breaks its catalog must be refused, or, in substitution mode, have the offending component replaced by `Unsupported` with readable text.

An `id` is either chosen by the author or `$` followed by the component's position (`$1.0` is the first child of the second component). Position ids do not change as more components are appended.

`When` shows its children while `condition` holds. `Else` must directly follow a `When` and shows when that condition is false.

## 5. Events

| Event | Accepted when |
| --- | --- |
| Input (`node`, `value`) | The component is visible, enabled and bound; the value has the right type and is within the component's declared range, length or options. |
| Press (`node`) | The component is visible, enabled and triggers an action. |

A host must check these rules itself and not rely on its widgets to enforce them. An event either applies completely or changes nothing. Interfaces that are still arriving can be shown but must refuse every event.

Statements run in order and see the effect of earlier ones:

- `{"set": name, "to": e}` assigns a state variable.
- `{"reset": [names]}` restores initial values; an empty list means all.
- `{"request": action, "with": {...}}` creates a request for an external action.

## 6. External actions

A request is inert data: the action name, parameters, the host-assigned instance and interface revision, the component used, and a sequence number. The host must decide what happens:

1. Refuse unless the host registered the action and the parameters match its definition.
2. Refuse unless a current grant covers this instance and this action.
3. Refuse if the interface changed since the user acted.
4. Ask the user in host UI, using the host's own description, unless the action only reads or the host waived confirmation. Destructive actions must always be confirmed.
5. Check 1 to 3 again after confirmation, because permission may have changed.
6. Execute at most once per instance and sequence number. A repeat returns the original receipt; a repeat with different contents is refused.
7. If the outcome is not known, record that and do not retry automatically.

## 7. Streaming

An implementation may accept a document in pieces. The result must not depend on where the input was split. A component must not appear until all of it has arrived and passed its checks. After an error the last valid interface remains available and later input is ignored.

## 8. Limits

Every implementation must bound its input and work. The reference defaults are:

| Limit | Default |
| --- | --- |
| Source or JSON size | 256 KiB |
| One text literal / one calculated text | 8 KiB / 64 KiB |
| Items in one list | 10,000 |
| Components / nesting | 2,000 / 32 |
| Expression size / nesting | 256 / 32 |
| State variables plus computed values | 256 |
| Actions / statements per action | 128 / 64 |
| Work per evaluation pass | 200,000 steps |

Text must not contain control characters other than newline and tab, or the directional embedding and override characters U+202A to U+202E, which can disguise what is displayed.

## 9. Not in this version

Live data, repeated components, changing a delivered document, saving and synchronizing state, localization, links, images and media. See the [roadmap](../docs/ROADMAP.md).
