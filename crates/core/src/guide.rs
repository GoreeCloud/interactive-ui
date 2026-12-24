//! Instructions that teach a language model to write interfaces.
//!
//! The component and action lists come from what the host really offers, so
//! the instructions cannot promise anything that would then be refused.

use crate::broker::ActionDef;
use crate::catalog::{Binding, Catalog, ComponentDef, PropType, ELSE, UNSUPPORTED, WHEN};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Every function with how to call it. A test compares this with the compiler.
pub(crate) const CALLS: [(&str, &str); 15] = [
    ("abs", "abs(x)"),
    ("avg", "avg(list)"),
    ("ceil", "ceil(x)"),
    ("clamp", "clamp(x, low, high)"),
    ("concat", "concat(a, b, ...)"),
    ("count", "count(list)"),
    ("floor", "floor(x)"),
    ("format", "format(x, decimals)"),
    ("length", "length(text)"),
    ("max", "max(a, b, ...)"),
    ("min", "min(a, b, ...)"),
    ("pow", "pow(x, whole_power)"),
    ("round", "round(x) or round(x, decimals)"),
    ("sqrt", "sqrt(x)"),
    ("sum", "sum(list)"),
];

const INTRODUCTION: &str = "\
# Interactive interfaces

Your reply can contain a small working interface that the user can operate at once. Use one when the user would want to change values, compare options or explore a result. When a sentence, list or table answers the question, write only that.

Put the interface in a fenced block marked `iui`, with your normal text around it:

```iui
interface SplitBill version \"1.0\" {
  state { bill: number = 120; people: integer = 4; tip: integer = 15 }
  computed {
    total = bill * (1 + tip / 100)
    each = total / people
  }
  view {
    Heading(\"Split the bill\")
    NumberInput(\"Bill\", bind: bill, min: 0, unit: \"USD\")
    Slider(\"Tip\", bind: tip, min: 0, max: 30, unit: \"%\")
    Slider(\"People\", bind: people, min: 1, max: 20)
    Metric(\"Each person pays\", format(each, 2), unit: \"USD\")
    When(tip == 0) { Status(\"No tip included\", tone: \"warning\") }
    Button(\"Start over\", action: restart)
  }
  action restart { state.reset() }
}
```

## Rules

- Keep the order: `state`, `computed`, `view`, then actions. Leave out what you do not need.
- `state` holds what the user can change: `name: type = value`. Types are `boolean`, `integer`, `number`, `string` and `list`. The value is written out, not calculated.
- `computed` holds results: `name = expression`. Use only names from above it. Results update by themselves whenever a value changes, so never write code to update them.
- Text stands in double quotes on one line. Join text with `concat`, never with `+`.
- `/` always gives a `number`. To put a result in an `integer`, use `round`, `floor` or `ceil`.
- A list holds single values, or rows of single values: `[[\"Rent\", 900], [\"Food\", cost]]`.
- `When(condition) { ... }` shows its content only while the condition holds. `Else { ... }` may follow it directly.
- An action is a list of assignments: `action add { count = count + 1 }`. `state.reset()` restores every starting value, and `state.reset(name)` restores one.
- Operators: `+ - * / %`, `== != < <= > >=`, `&& || !`, and `condition ? a : b`.
- There are no loops, dates, random values, links, images, HTML, styles or scripts. Do not invent components, properties or functions.
- Give inputs sensible starting values and limits, so that the result is useful before the user touches anything.
- Say in your text what the interface assumes. Never claim that it saved, sent or changed anything.
";

/// Instructions for a model, to add to its system message.
///
/// List the actions the host will really grant. With none, the model is told
/// that nothing outside the interface can be used.
pub fn guide(catalog: &Catalog, actions: &[ActionDef]) -> String {
    let mut out = INTRODUCTION.to_owned();
    out.push_str("\n## Functions\n\n");
    let calls: Vec<String> = CALLS.iter().map(|(_, call)| format!("`{call}`")).collect();
    out.push_str(&calls.join(", "));
    out.push_str(
        ".\n\n## Components\n\nValues without a type come first and are given in that order without a name, as in `Metric(\"Total\", total)`. Write everything else as `name: value`. `?` marks what may be left out.\n\n",
    );

    let shared = shared_choices(catalog);
    for def in catalog
        .iter()
        .filter(|d| ![WHEN, ELSE, UNSUPPORTED].contains(&d.name.as_str()))
    {
        let _ = writeln!(out, "- `{}`", signature(def, &shared));
    }
    for (name, options) in &shared {
        let _ = write!(out, "\n`{name}` is one of {}.", quoted(options));
    }
    if !shared.is_empty() {
        out.push('\n');
    }

    out.push_str("\n## Actions outside the interface\n\n");
    if actions.is_empty() {
        out.push_str("None are available. Do not use `request`.\n");
        return out;
    }
    out.push_str(
        "A button can ask the app for one of these with `request`. The app asks the user first where needed, and the interface never learns the answer. Use no others, and never say that one was carried out.\n\n",
    );
    for action in actions {
        let params: Vec<String> = action
            .params
            .iter()
            .map(|p| {
                let mark = if p.required { "" } else { "?" };
                format!(", {}{mark}: {}", p.name, p.ty)
            })
            .collect();
        let _ = writeln!(
            out,
            "- `request(\"{}\"{})`: {}",
            action.name,
            params.concat(),
            one_line(&action.description)
        );
    }
    out.push_str("\nExample: `action ask { request(\"");
    out.push_str(&actions[0].name);
    out.push('"');
    for param in actions[0].params.iter().filter(|p| p.required) {
        let _ = write!(out, ", {0}: {0}", param.name);
    }
    out.push_str(") }` with those names in `state`.\n");
    out
}

/// Fixed choices that several components use under one name.
fn shared_choices(catalog: &Catalog) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, (Vec<String>, usize)> = BTreeMap::new();
    let mut mixed = Vec::new();
    for prop in catalog.iter().flat_map(|d| &d.props) {
        if let PropType::Choice(options) = &prop.ty {
            let entry = found
                .entry(prop.name.clone())
                .or_insert_with(|| (options.clone(), 0));
            entry.1 += 1;
            if entry.0 != *options {
                mixed.push(prop.name.clone());
            }
        }
    }
    found
        .into_iter()
        .filter(|(name, (_, uses))| *uses > 1 && !mixed.contains(name))
        .map(|(name, (options, _))| (name, options))
        .collect()
}

fn quoted(options: &[String]) -> String {
    let options: Vec<String> = options.iter().map(|o| format!("`\"{o}\"`")).collect();
    options.join(", ")
}

fn signature(def: &ComponentDef, shared: &BTreeMap<String, Vec<String>>) -> String {
    let mut parts = Vec::new();
    for (i, prop) in def.props.iter().enumerate() {
        let mark = if prop.required { "" } else { "?" };
        let ty = match &prop.ty {
            PropType::Text => "text".to_owned(),
            PropType::Boolean => "boolean".to_owned(),
            PropType::Integer => "integer".to_owned(),
            PropType::Number => "number".to_owned(),
            PropType::List => "list".to_owned(),
            PropType::Choice(_) if shared.contains_key(&prop.name) => prop.name.clone(),
            PropType::Choice(options) => options
                .iter()
                .map(|o| format!("\"{o}\""))
                .collect::<Vec<_>>()
                .join(" or "),
        };
        // Others may be unnamed too, but naming them tells the model more.
        parts.push(if i < def.positional && matches!(prop.ty, PropType::Text) {
            format!("{}{mark}", prop.name)
        } else {
            format!("{}{mark}: {ty}", prop.name)
        });
    }
    if let Some(binding) = def.binding {
        parts.push(format!(
            "bind: {}",
            match binding {
                Binding::Text => "string state",
                Binding::Numeric => "integer or number state",
                Binding::Boolean => "boolean state",
                Binding::Option => "string or number state",
            }
        ));
    }
    if def.action {
        parts.push("action: name".to_owned());
    }
    let children = if def.children { " { ... }" } else { "" };
    if parts.is_empty() {
        format!("{}{children}", def.name)
    } else {
        format!("{}({}){children}", def.name, parts.join(", "))
    }
}

/// Host text, kept from breaking the list it stands in.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Function;

    #[test]
    fn every_function_is_taught() {
        assert!(Function::names().eq(CALLS.iter().map(|c| c.0)));
        assert!(CALLS.iter().all(|(name, call)| call.starts_with(name)));
    }
}
