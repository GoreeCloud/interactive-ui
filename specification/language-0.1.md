# InteractiveUI language 0.1

Internal document revision: rev.4. External document version: 0.4.0. Last edited: 2026-12-26T12:54:31+00:00.

**Status: draft, implemented by `interactive-ui-core` 0.1.0-alpha.1.**

A compact way to write an interface. It compiles to the [canonical form](protocol-0.1.md) and can express nothing more. Files use the extension `.iui` and are UTF-8.

```text
interface TipCalculator version "1.0" {
  state { bill: number = 40; percent: integer = 15 }
  computed { tip = bill * percent / 100 }
  view {
    NumberInput("Bill", bind: bill, min: 0)
    Slider("Tip", bind: percent, min: 0, max: 30, unit: "%")
    Metric("Total", format(bill + tip, 2))
    When(percent > 20) { Status("Generous!", tone: "success") }
    Button("Start over", action: clear)
  }
  action clear { state.reset() }
}
```

## Structure

Sections are optional but must appear in the order `state`, `computed`, `view`. Actions can appear anywhere in the interface, as long as the names they use are declared before them. Items may be separated by `;` or just by space. Comments run from `//` to the end of the line.

Names use ASCII letters, digits and `_`, start with a letter or `_`, and have at most 64 characters.

## Values

`true`, `false`, `12`, `-3.5`, `"text"`, `[1, 2, 3]`, `[["a", 1], ["b", 2]]`. Text stays on one line and supports `\n`, `\t`, `\"`, `\\` and `\u{1F600}`.

A starting value in `state` must be a literal of the declared type: `boolean`, `integer`, `number`, `string` or `list`.

## Operators

From loosest to tightest; operators on one line group from the left.

| Operators | Operands | Result |
| --- | --- | --- |
| `c ? a : b` | A boolean and two values of one type | That type |
| <code>&#124;&#124;</code> | Booleans | Boolean |
| `&&` | Booleans | Boolean |
| `==` `!=` | Two numbers, or two single values of one type | Boolean |
| `<` `<=` `>` `>=` | Numbers | Boolean |
| `+` `-` | Numbers | Integer if both are, otherwise number |
| `*` `/` `%` | Numbers | As above, except that `/` always gives a number |
| `-x` `!x` | A number; a boolean | Same type |

Use `concat` to join text. `%` takes the sign of its left operand.

## Functions

| Function | Result |
| --- | --- |
| `abs(x)` | Distance from zero |
| `min(a, b, ...)`, `max(a, b, ...)` | Smallest or largest of 2 to 32 numbers |
| `clamp(x, low, high)` | `x` limited to the range |
| `floor(x)`, `ceil(x)`, `round(x)` | An integer |
| `round(x, digits)` | A number rounded to 0 to 12 decimals |
| `format(x, digits)` | Text with exactly 0 to 12 decimals |
| `pow(x, n)` | `x` to a whole power from -1024 to 1024. `n` may be a `number`, such as `years * 12`; a fraction gives an error value |
| `sqrt(x)` | Square root |
| `sum(list)`, `avg(list)`, `count(list)` | Over a list; `avg` of an empty list is unavailable |
| `length(text)` | Number of characters |
| `concat(a, b, ...)` | Text made from 1 to 32 single values |

`round` and `format` round as on paper: halves go away from zero, judged on the first 15 significant digits. So `format(1.005, 2)` is `1.01`, although the nearest binary number lies slightly below 1.005.

## Components

`Name(properties) { children }`. All required properties can be given without a name, in the order that `iui components --json` lists them, and in some components more. Naming everything after the first value or two is easier to read. Three property names are special:

- `bind: name` connects an input to a state variable.
- `action: name` connects a button to an action.
- `id: "name"` gives a component a fixed identity.

| Group | Components |
| --- | --- |
| Layout | `Row` `Column` `Section` `When` `Else` |
| Text and status | `Text` `Heading` `Metric` `Progress` `Status` `Warning` |
| Input | `TextInput` `NumberInput` `Slider` `Switch` `Select` `Button` |
| Data | `Table` `Chart` |

`tone` is one of `neutral`, `info`, `success`, `warning` or `danger`. Hosts must not rely on color alone to show it.

## Actions

```text
action order {
  attempts = attempts + 1
  request("shop.order", item: item, attempt: attempts)
  state.reset(item)
}
```

`request` asks the host to consider an external action. It never performs one, and the interface cannot learn whether it was allowed. See [section 6 of the protocol](protocol-0.1.md#6-external-actions).

## In a model's answer

An answer is ordinary Markdown. An interface stands in it as a fenced code block whose first word is `iui`:

````text
Here is a calculator:

```iui
interface ...
```

It assumes a fixed rate.
````

Fences follow CommonMark: three or more backticks or tildes, indented by at most three spaces, closed by a fence of the same kind that is at least as long. Every other code block is text, including one that shows an `iui` block as an example. A block still open when the answer ends is an unfinished interface. An answer can hold 16 interfaces; further blocks stay text. Each interface is separate and has its own state.
