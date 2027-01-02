//! Core of InteractiveUI: portable, bounded, model-agnostic interfaces.
//!
//! Untrusted text goes through [`Compiler`] or [`Document::from_json`] and
//! becomes a validated [`Document`]. A host runs it as an [`Instance`], draws
//! the result of [`Instance::render`] with its own components, and decides
//! about external effects with a [`broker::Broker`].
//!
//! ```
//! use interactive_ui_core::{compile, Catalog, Event, Instance, Limits, Value};
//!
//! let source = r#"
//!     interface Counter version "1.0" {
//!       state { count: integer = 0 }
//!       view {
//!         Metric("Count", count)
//!         Button("Add", id: "add", action: add)
//!       }
//!       action add { count = count + 1 }
//!     }
//! "#;
//! let (catalog, limits) = (Catalog::standard(), Limits::default());
//! let document = compile(source, &catalog, &limits)?;
//! let mut ui = Instance::new(document, catalog, limits, "example", 1);
//! ui.dispatch(&Event::Press { node: "add".into() })?;
//! assert_eq!(ui.state("count"), Some(&Value::Int(1)));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]

pub mod broker;
mod catalog;
mod compiler;
mod diagnostic;
mod document;
mod expr;
mod guide;
pub mod json;
mod lexer;
mod limits;
mod reply;
mod runtime;
mod saved;
mod text;
mod value;

pub use catalog::{Binding, Catalog, ComponentDef, PropDef, PropType};
pub use compiler::{compile, Compiler, Recovery, Update};
pub use diagnostic::{Code, Diagnostic, Position};
pub use document::{
    ActionDecl, ComputedDecl, Document, Node, StateDecl, Statement, PROTOCOL_VERSION,
};
pub use expr::{BinaryOp, EvalError, Expr, Function, UnaryOp};
pub use guide::guide;
pub use limits::Limits;
pub use reply::{ReplyPart, ReplyReader};
pub use runtime::{ActionRequest, Event, EventError, Instance, Outcome, RenderNode};
pub use saved::SavedInputError;
pub use text::to_text;
pub use value::{Type, Value};
