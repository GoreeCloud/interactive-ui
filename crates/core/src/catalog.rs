//! Component contracts: what a producer may ask for and a host must render.

use crate::json::Json;
use crate::value::Type;
use std::collections::BTreeMap;

/// The value a component property accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropType {
    /// Any single value, displayed as text.
    Text,
    Boolean,
    Integer,
    /// An integer or a number.
    Number,
    List,
    /// A literal chosen from a fixed set.
    Choice(Vec<String>),
}

impl PropType {
    pub(crate) fn accepts(&self, ty: Type) -> bool {
        match self {
            PropType::Text => ty.is_scalar(),
            PropType::Boolean => ty == Type::Boolean,
            PropType::Integer => ty == Type::Integer,
            PropType::Number => ty.is_numeric(),
            PropType::List => ty == Type::List,
            PropType::Choice(_) => ty == Type::String,
        }
    }

    pub(crate) fn describe(&self) -> String {
        match self {
            PropType::Text => "a single value".into(),
            PropType::Boolean => "a boolean".into(),
            PropType::Integer => "an integer".into(),
            PropType::Number => "a number".into(),
            PropType::List => "a list".into(),
            PropType::Choice(options) => format!("one of: {}", options.join(", ")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropDef {
    pub name: String,
    pub ty: PropType,
    pub required: bool,
}

/// How a component edits state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    Text,
    Numeric,
    Boolean,
    /// Text or a number, limited to the component's `options`.
    Option,
}

impl Binding {
    pub(crate) fn accepts(self, ty: Type) -> bool {
        match self {
            Binding::Text => ty == Type::String,
            Binding::Numeric => ty.is_numeric(),
            Binding::Boolean => ty == Type::Boolean,
            Binding::Option => ty == Type::String || ty.is_numeric(),
        }
    }
}

/// The contract for one component type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentDef {
    pub name: String,
    /// Accessibility role the host must expose.
    pub role: String,
    /// Properties in positional order. See [`ComponentDef::unnamed`].
    pub props: Vec<PropDef>,
    pub positional: usize,
    /// Set for components that edit state; they must be bound.
    pub binding: Option<Binding>,
    /// Whether the component triggers a declared action.
    pub action: bool,
    pub children: bool,
}

impl ComponentDef {
    pub fn new(name: &str, role: &str) -> Self {
        ComponentDef {
            name: name.into(),
            role: role.into(),
            props: Vec::new(),
            positional: 0,
            binding: None,
            action: false,
            children: false,
        }
    }

    pub fn required(self, name: &str, ty: PropType) -> Self {
        self.prop(name, ty, true)
    }

    pub fn optional(self, name: &str, ty: PropType) -> Self {
        self.prop(name, ty, false)
    }

    fn prop(mut self, name: &str, ty: PropType, required: bool) -> Self {
        self.props.push(PropDef {
            name: name.into(),
            ty,
            required,
        });
        self
    }

    /// How many properties may be given without a name, in order.
    ///
    /// At least every leading required one. Models often write
    /// `Select("Size", ["S", "M"], bind: size)`, which can mean only one thing.
    pub fn unnamed(&self) -> usize {
        let required = self.props.iter().take_while(|p| p.required).count();
        self.positional.max(required)
    }

    /// Allow the first `count` properties to be written without a name.
    pub fn positional(mut self, count: usize) -> Self {
        self.positional = count;
        self
    }

    pub fn bound(mut self, binding: Binding) -> Self {
        self.binding = Some(binding);
        self
    }

    pub fn triggers_action(mut self) -> Self {
        self.action = true;
        self
    }

    pub fn container(mut self) -> Self {
        self.children = true;
        self
    }

    pub(crate) fn prop_def(&self, name: &str) -> Option<&PropDef> {
        self.props.iter().find(|p| p.name == name)
    }

    /// Whether a user can operate this component.
    pub fn is_interactive(&self) -> bool {
        self.binding.is_some() || self.action
    }
}

/// Component used in place of one the host does not support.
pub const UNSUPPORTED: &str = "Unsupported";
/// Conditional container shown while its `condition` holds.
pub const WHEN: &str = "When";
/// Conditional container shown when the preceding `When` is not.
pub const ELSE: &str = "Else";

/// The set of components a host accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    components: BTreeMap<String, ComponentDef>,
}

impl Catalog {
    /// A catalog with only the structural components.
    pub fn minimal() -> Self {
        let mut catalog = Catalog {
            components: BTreeMap::new(),
        };
        catalog.register(
            ComponentDef::new(WHEN, "group")
                .required("condition", PropType::Boolean)
                .positional(1)
                .container(),
        );
        catalog.register(ComponentDef::new(ELSE, "group").container());
        catalog.register(
            ComponentDef::new(UNSUPPORTED, "note")
                .required("component", PropType::Text)
                .required("text", PropType::Text)
                .positional(2)
                .container(),
        );
        catalog
    }

    /// The version 0.1 standard component set.
    pub fn standard() -> Self {
        use PropType::{Boolean, Integer, List, Number, Text};
        let choice =
            |options: &[&str]| PropType::Choice(options.iter().map(|o| (*o).into()).collect());
        let tone = || choice(&["neutral", "info", "success", "warning", "danger"]);
        let mut catalog = Catalog::minimal();
        for def in [
            ComponentDef::new("Text", "text")
                .required("text", Text)
                .positional(1),
            ComponentDef::new("Heading", "heading")
                .required("text", Text)
                .optional("level", Integer)
                .positional(1),
            ComponentDef::new("Row", "group").container(),
            ComponentDef::new("Column", "group").container(),
            ComponentDef::new("Section", "region")
                .required("title", Text)
                .positional(1)
                .container(),
            ComponentDef::new("Metric", "group")
                .required("label", Text)
                .required("value", Text)
                .optional("unit", Text)
                .optional("tone", tone())
                .positional(2),
            ComponentDef::new("Progress", "progressbar")
                .required("value", Number)
                .required("max", Number)
                .optional("label", Text)
                .optional("tone", tone()),
            ComponentDef::new("Status", "status")
                .required("text", Text)
                .optional("tone", tone())
                .positional(1),
            ComponentDef::new("Warning", "alert")
                .required("text", Text)
                .positional(1),
            ComponentDef::new("TextInput", "textbox")
                .required("label", Text)
                .optional("placeholder", Text)
                .optional("maxLength", Integer)
                .optional("disabled", Boolean)
                .positional(1)
                .bound(Binding::Text),
            ComponentDef::new("NumberInput", "spinbutton")
                .required("label", Text)
                .optional("min", Number)
                .optional("max", Number)
                .optional("step", Number)
                .optional("unit", Text)
                .optional("disabled", Boolean)
                .positional(1)
                .bound(Binding::Numeric),
            ComponentDef::new("Slider", "slider")
                .required("label", Text)
                .required("min", Number)
                .required("max", Number)
                .optional("step", Number)
                .optional("unit", Text)
                .optional("disabled", Boolean)
                .positional(1)
                .bound(Binding::Numeric),
            ComponentDef::new("Switch", "switch")
                .required("label", Text)
                .optional("disabled", Boolean)
                .positional(1)
                .bound(Binding::Boolean),
            ComponentDef::new("Select", "combobox")
                .required("label", Text)
                .required("options", List)
                .optional("disabled", Boolean)
                .positional(1)
                .bound(Binding::Option),
            ComponentDef::new("Button", "button")
                .required("label", Text)
                .optional("tone", tone())
                .optional("disabled", Boolean)
                .positional(1)
                .triggers_action(),
            ComponentDef::new("Table", "table")
                .required("label", Text)
                .required("columns", List)
                .required("rows", List)
                .positional(1),
            ComponentDef::new("Chart", "figure")
                .required("label", Text)
                .required("kind", choice(&["bar", "line"]))
                .required("labels", List)
                .required("values", List)
                .optional("unit", Text)
                .positional(1),
        ] {
            catalog.register(def);
        }
        catalog
    }

    /// Add a component, replacing any with the same name.
    pub fn register(&mut self, def: ComponentDef) {
        self.components.insert(def.name.clone(), def);
    }

    /// Withdraw a component. Structural components cannot be withdrawn.
    pub fn remove(&mut self, name: &str) -> bool {
        !matches!(name, WHEN | ELSE | UNSUPPORTED) && self.components.remove(name).is_some()
    }

    pub fn get(&self, name: &str) -> Option<&ComponentDef> {
        self.components.get(name)
    }

    /// Components in alphabetical order.
    pub fn iter(&self) -> impl Iterator<Item = &ComponentDef> {
        self.components.values()
    }

    /// Machine-readable manifest, suitable for guiding a producer.
    pub fn to_json(&self) -> Json {
        let text = |s: &str| Json::Str(s.into());
        Json::Arr(
            self.iter()
                .map(|def| {
                    let props = def
                        .props
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            Json::Obj(vec![
                                ("name".into(), text(&p.name)),
                                ("accepts".into(), text(&p.ty.describe())),
                                ("required".into(), Json::Bool(p.required)),
                                ("positional".into(), Json::Bool(i < def.unnamed())),
                            ])
                        })
                        .collect();
                    Json::Obj(vec![
                        ("name".into(), text(&def.name)),
                        ("role".into(), text(&def.role)),
                        ("props".into(), Json::Arr(props)),
                        ("binds".into(), Json::Bool(def.binding.is_some())),
                        ("action".into(), Json::Bool(def.action)),
                        ("children".into(), Json::Bool(def.children)),
                    ])
                })
                .collect(),
        )
    }
}

impl Default for Catalog {
    fn default() -> Self {
        Catalog::standard()
    }
}
