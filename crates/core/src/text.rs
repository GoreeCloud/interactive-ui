//! Readable plain-text form of a rendered interface.
//!
//! Used where no graphical renderer exists and as the fallback that every host
//! can show. It carries the same information, including why a value is missing.

use crate::runtime::RenderNode;
use crate::value::Value;

/// Render components as plain text, one line per component where possible.
pub fn to_text(nodes: &[RenderNode]) -> String {
    let mut out = String::new();
    write_nodes(&mut out, nodes, 0);
    out
}

fn write_nodes(out: &mut String, nodes: &[RenderNode], level: usize) {
    for node in nodes {
        write_node(out, node, level);
    }
}

fn line(out: &mut String, level: usize, text: &str) {
    for part in text.split('\n') {
        for _ in 0..level {
            out.push_str("  ");
        }
        out.push_str(part);
        out.push('\n');
    }
}

fn write_node(out: &mut String, node: &RenderNode, level: usize) {
    let prop = |name: &str| match (node.props.get(name), node.unavailable.get(name)) {
        (Some(value), _) => value.to_string(),
        (None, Some(reason)) => format!("unavailable ({reason})"),
        (None, None) => String::new(),
    };
    let unit = match prop("unit") {
        unit if unit.is_empty() => unit,
        unit => format!(" {unit}"),
    };
    let state = match &node.value {
        Some(value) => value.to_string(),
        None => String::new(),
    };
    let off = if node.enabled { "" } else { " (disabled)" };
    let inner = match node.component.as_str() {
        "Row" | "Column" | "When" | "Else" => level,
        "Text" | "Status" => {
            line(out, level, &prop("text"));
            level
        }
        "Heading" => {
            line(out, level, &format!("# {}", prop("text")));
            level
        }
        "Section" => {
            line(out, level, &format!("## {}", prop("title")));
            level + 1
        }
        "Metric" => {
            line(
                out,
                level,
                &format!("{}: {}{unit}", prop("label"), prop("value")),
            );
            level
        }
        "Progress" => {
            let label = prop("label");
            let label = if label.is_empty() { "Progress" } else { &label };
            line(
                out,
                level,
                &format!("{label}: {} of {}", prop("value"), prop("max")),
            );
            level
        }
        "Warning" => {
            line(out, level, &format!("Warning: {}", prop("text")));
            level
        }
        "Button" => {
            line(out, level, &format!("[{}]{off}", prop("label")));
            level
        }
        "Slider" | "NumberInput" => {
            let range = match (prop("min"), prop("max")) {
                (min, max) if min.is_empty() && max.is_empty() => String::new(),
                (min, max) if max.is_empty() => format!(" (at least {min})"),
                (min, max) if min.is_empty() => format!(" (at most {max})"),
                (min, max) => format!(" ({min} to {max})"),
            };
            line(
                out,
                level,
                &format!("{}: {state}{unit}{range}{off}", prop("label")),
            );
            level
        }
        "TextInput" | "Switch" => {
            line(out, level, &format!("{}: {state}{off}", prop("label")));
            level
        }
        "Select" => {
            line(
                out,
                level,
                &format!(
                    "{}: {state} (options: {}){off}",
                    prop("label"),
                    prop("options")
                ),
            );
            level
        }
        "Table" => {
            line(out, level, &prop("label"));
            line(out, level + 1, &cells(node.props.get("columns")));
            match node.props.get("rows") {
                Some(Value::List(rows)) => {
                    for row in rows {
                        line(out, level + 1, &cells(Some(row)));
                    }
                }
                _ => line(out, level + 1, &prop("rows")),
            }
            level
        }
        "Chart" => {
            line(out, level, &format!("{} (chart)", prop("label")));
            match (node.props.get("labels"), node.props.get("values")) {
                (Some(Value::List(labels)), Some(Value::List(values))) => {
                    for (label, value) in labels.iter().zip(values) {
                        line(out, level + 1, &format!("{label}: {value}{unit}"));
                    }
                }
                _ => line(out, level + 1, &prop("values")),
            }
            level
        }
        "Unsupported" => {
            let text = format!(
                "[{} is not available here] {}",
                prop("component"),
                prop("text")
            );
            line(out, level, text.trim_end());
            level
        }
        other => {
            // A host component: show whatever text it carries.
            let props: Vec<String> = node.props.values().map(Value::to_string).collect();
            line(out, level, &format!("{other}: {}", props.join(", ")));
            level + 1
        }
    };
    write_nodes(out, &node.children, inner);
}

fn cells(row: Option<&Value>) -> String {
    match row {
        Some(Value::List(cells)) => cells
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join(" | "),
        Some(value) => value.to_string(),
        None => String::new(),
    }
}
