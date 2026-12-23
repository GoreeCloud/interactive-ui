//! What a model is told must match what the compiler accepts.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use interactive_ui_core::broker::{ActionDef, Effect};
use interactive_ui_core::{
    compile, guide, Catalog, ComponentDef, Limits, PropType, ReplyPart, ReplyReader, Type,
};

fn restart() -> ActionDef {
    ActionDef::new("service.restart", "Restart a\n service", Effect::Write)
        .param("service", Type::String, true)
        .param("reason", Type::String, false)
}

#[test]
fn its_example_compiles() {
    let mut reader = ReplyReader::new();
    let mut parts = reader.push(&guide(&Catalog::standard(), &[]));
    parts.extend(reader.end());
    let sources: Vec<&String> = parts
        .iter()
        .filter_map(|p| match p {
            ReplyPart::Source(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(sources.len(), 1);
    compile(sources[0], &Catalog::standard(), &Limits::default()).unwrap();
}

#[test]
fn it_names_every_component_and_property() {
    let catalog = Catalog::standard();
    let text = guide(&catalog, &[]);
    for def in catalog.iter().filter(|d| d.name != "Unsupported") {
        if ["When", "Else"].contains(&def.name.as_str()) {
            assert!(text.contains(&format!("`{}", def.name)));
            continue;
        }
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("- `{}", def.name)))
            .unwrap_or_else(|| panic!("{} is missing", def.name));
        for prop in &def.props {
            assert!(line.contains(&prop.name), "{}.{}", def.name, prop.name);
        }
    }
    // Models pay for every word, on every request.
    assert!(text.len() < 5_000, "{} bytes", text.len());
}

#[test]
fn it_follows_the_host() {
    let mut catalog = Catalog::standard();
    catalog.remove("Chart");
    catalog.register(
        ComponentDef::new("Map", "figure")
            .required("place", PropType::Text)
            .optional("zoom", PropType::Integer)
            .positional(1),
    );
    let text = guide(&catalog, &[restart()]);
    assert!(!text.contains("Chart"));
    assert!(text.contains("- `Map(place, zoom?: integer)`"));
    // Host text stays inside its own line of the list.
    assert!(text.contains(
        "- `request(\"service.restart\", service: string, reason?: string)`: Restart a service\n"
    ));
    assert!(!text.contains("None are available"));
    assert!(guide(&catalog, &[]).contains("Do not use `request`"));
}
