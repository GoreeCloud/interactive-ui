//! `iui`: validate, compile and preview InteractiveUI interfaces.

use interactive_ui_core::json::Json;
use interactive_ui_core::{
    to_text, Catalog, Compiler, Diagnostic, Document, Event, Instance, Limits, Node, Recovery,
    RenderNode, Value, PROTOCOL_VERSION,
};
use std::io::{Read, Write};
use std::process::ExitCode;

const HELP: &str = "\
Validate, compile and preview InteractiveUI interfaces.

Usage:
  iui validate FILE [--lenient] [--json]
  iui compile FILE [--lenient] [--compact]
  iui preview FILE [--lenient] [--json] [--set NAME=VALUE | --press ID]...
  iui components [--json]
  iui --version

FILE is an .iui source file or canonical .json; use - for standard input.

  --lenient    Replace components that fail their checks with readable text
  --set        Enter a value, as a user would, in the control bound to NAME
  --press      Press the button with this id; external actions are only shown
  --json       Print machine-readable output
  --compact    Omit whitespace from the compiled JSON

Exit status: 0 on success, 1 if the interface or an event is not valid,
2 if the command could not be run.
";

enum Failure {
    /// The interface or an event was rejected.
    Rejected(String),
    /// As `Rejected`, but as JSON for standard output.
    Report(String),
    /// The command was used incorrectly or a file could not be read.
    Usage(String),
}

#[derive(Default)]
struct Options {
    file: Option<String>,
    lenient: bool,
    json: bool,
    compact: bool,
    steps: Vec<Step>,
}

enum Step {
    Set(String, String),
    Press(String),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = run(&args).and_then(|output| {
        // A closed pipe, as in `iui ... | head`, is not a failure.
        match std::io::stdout().write_all(output.as_bytes()) {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                Err(Failure::Usage(format!("cannot write output: {e}")))
            }
            _ => Ok(()),
        }
    });
    let (message, code) = match result {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Failure::Rejected(message)) => (message, 1),
        Err(Failure::Report(json)) => {
            let _ = writeln!(std::io::stdout(), "{json}");
            return ExitCode::from(1);
        }
        Err(Failure::Usage(message)) => (message, 2),
    };
    let _ = writeln!(std::io::stderr(), "iui: {message}");
    ExitCode::from(code)
}

fn run(args: &[String]) -> Result<String, Failure> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(HELP.into());
    };
    let options = parse_options(rest)?;
    match command.as_str() {
        "help" | "--help" | "-h" => Ok(HELP.into()),
        "--version" | "-V" => Ok(format!(
            "iui {} (protocol {PROTOCOL_VERSION})\n",
            env!("CARGO_PKG_VERSION")
        )),
        "components" => Ok(components(&options)),
        "validate" => validate(&options),
        "compile" => {
            let (document, warnings) = load(&options)?;
            warn(&warnings);
            let json = document.to_json();
            Ok(if options.compact {
                json.to_compact() + "\n"
            } else {
                json.to_pretty()
            })
        }
        "preview" => preview(&options),
        other => Err(Failure::Usage(format!(
            "unknown command `{}`; run `iui help`",
            other.escape_debug()
        ))),
    }
}

fn parse_options(args: &[String]) -> Result<Options, Failure> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |what: &str| {
            args.next()
                .cloned()
                .ok_or_else(|| Failure::Usage(format!("{arg} needs {what}")))
        };
        match arg.as_str() {
            "--lenient" => options.lenient = true,
            "--json" => options.json = true,
            "--compact" => options.compact = true,
            "--press" => options.steps.push(Step::Press(value("a component id")?)),
            "--set" => {
                let pair = value("NAME=VALUE")?;
                let (name, value) = pair
                    .split_once('=')
                    .ok_or_else(|| Failure::Usage("--set needs NAME=VALUE".into()))?;
                options.steps.push(Step::Set(name.into(), value.into()));
            }
            flag if flag.starts_with("--") => {
                return Err(Failure::Usage(format!(
                    "unknown option `{}`; run `iui help`",
                    flag.escape_debug()
                )))
            }
            _ if options.file.is_some() => {
                return Err(Failure::Usage("only one FILE can be given".into()))
            }
            file => options.file = Some(file.into()),
        }
    }
    Ok(options)
}

fn read_source(path: &str, limit: usize) -> Result<Vec<u8>, Failure> {
    let failed =
        |e: std::io::Error| Failure::Usage(format!("cannot read `{}`: {e}", path.escape_debug()));
    // One byte past the limit is enough for the compiler to reject it.
    let limit = limit as u64 + 1;
    let mut source = Vec::new();
    if path == "-" {
        std::io::stdin().lock().take(limit).read_to_end(&mut source)
    } else {
        std::fs::File::open(path)
            .map_err(failed)?
            .take(limit)
            .read_to_end(&mut source)
    }
    .map_err(failed)?;
    Ok(source)
}

fn load(options: &Options) -> Result<(Document, Vec<Diagnostic>), Failure> {
    let path = options
        .file
        .as_deref()
        .ok_or_else(|| Failure::Usage("a FILE is needed; run `iui help`".into()))?;
    let limits = Limits::default();
    let source = read_source(path, limits.source_bytes)?;
    let rejected = |d: Diagnostic| {
        if options.json {
            let report = vec![
                ("valid".into(), Json::Bool(false)),
                ("error".into(), d.to_json()),
            ];
            Failure::Report(Json::Obj(report).to_compact())
        } else {
            Failure::Rejected(d.to_string())
        }
    };
    let first = source.iter().find(|b| !b.is_ascii_whitespace());
    if first == Some(&b'{') {
        let text = String::from_utf8(source)
            .map_err(|_| Failure::Rejected("input is not UTF-8".into()))?;
        let document = Document::from_json(&text, &Catalog::standard(), &limits);
        return Ok((document.map_err(rejected)?, Vec::new()));
    }
    let recovery = if options.lenient {
        Recovery::Substitute
    } else {
        Recovery::Strict
    };
    let mut compiler = Compiler::new(Catalog::standard(), limits, recovery);
    compiler.push_bytes(&source).map_err(rejected)?;
    compiler.end().map_err(rejected)?;
    Ok((compiler.document().clone(), compiler.warnings().to_vec()))
}

fn warn(warnings: &[Diagnostic]) {
    for warning in warnings {
        let _ = writeln!(std::io::stderr(), "iui: warning: {warning}");
    }
}

fn validate(options: &Options) -> Result<String, Failure> {
    let (document, warnings) = load(options)?;
    let external = document.external_actions();
    if options.json {
        return Ok(Json::Obj(vec![
            ("valid".into(), Json::Bool(true)),
            ("name".into(), Json::Str(document.name().into())),
            ("version".into(), Json::Str(document.version().into())),
            (
                "externalActions".into(),
                Json::Arr(external.iter().map(|a| Json::Str((*a).into())).collect()),
            ),
            (
                "warnings".into(),
                Json::Arr(warnings.iter().map(Diagnostic::to_json).collect()),
            ),
        ])
        .to_compact()
            + "\n");
    }
    warn(&warnings);
    let mut out = format!("{} {} is valid\n", document.name(), document.version());
    if !external.is_empty() {
        let names: Vec<&str> = external.into_iter().collect();
        out += &format!("External actions: {}\n", names.join(", "));
    }
    Ok(out)
}

fn components(options: &Options) -> String {
    let catalog = Catalog::standard();
    if options.json {
        return catalog.to_json().to_pretty();
    }
    let mut out = String::new();
    for def in catalog.iter() {
        let mut parts: Vec<String> = def
            .props
            .iter()
            .map(|p| format!("{}{}", p.name, if p.required { "" } else { "?" }))
            .collect();
        if def.binding.is_some() {
            parts.push("bind".into());
        }
        if def.action {
            parts.push("action".into());
        }
        let body = if def.children { " { ... }" } else { "" };
        out += &format!("{}({}){body}\n", def.name, parts.join(", "));
    }
    out
}

fn bound_node<'a>(nodes: &'a [RenderNode], document: &'a Document, name: &str) -> Option<&'a str> {
    fn binds(nodes: &[Node], id: &str, name: &str) -> bool {
        nodes.iter().any(|n| {
            (n.id == id && n.bind.as_deref() == Some(name)) || binds(&n.children, id, name)
        })
    }
    nodes.iter().find_map(|n| {
        if binds(document.view(), &n.id, name) {
            Some(n.id.as_str())
        } else {
            bound_node(&n.children, document, name)
        }
    })
}

/// Read a command-line value as the kind of value the variable already holds.
fn read_value(current: &Value, text: &str) -> Option<Value> {
    match current {
        Value::Str(_) => Some(Value::Str(text.into())),
        Value::Bool(_) => match text {
            "true" | "yes" | "on" => Some(Value::Bool(true)),
            "false" | "no" | "off" => Some(Value::Bool(false)),
            _ => None,
        },
        Value::Int(_) => text.parse().ok().map(Value::Int),
        Value::Num(_) => text.parse().ok().map(Value::Num),
        Value::List(_) => None,
    }
}

fn preview(options: &Options) -> Result<String, Failure> {
    let (document, warnings) = load(options)?;
    warn(&warnings);
    let mut ui = Instance::new(
        document,
        Catalog::standard(),
        Limits::default(),
        "preview",
        1,
    );
    let mut requests = Vec::new();
    for step in &options.steps {
        let event = match step {
            Step::Press(id) => Event::Press { node: id.clone() },
            Step::Set(name, text) => {
                let shown = name.escape_debug();
                let rendered = ui.render();
                let node = bound_node(&rendered, ui.document(), name).ok_or_else(|| {
                    Failure::Rejected(format!("no visible control edits `{shown}`"))
                })?;
                let value = ui
                    .state(name)
                    .and_then(|current| read_value(current, text))
                    .ok_or_else(|| {
                        Failure::Rejected(format!("the value for `{shown}` has the wrong type"))
                    })?;
                Event::Input {
                    node: node.into(),
                    value,
                }
            }
        };
        let outcome = ui.dispatch(&event).map_err(|e| {
            let (Step::Press(target) | Step::Set(target, _)) = step;
            Failure::Rejected(format!("`{}`: {e}", target.escape_debug()))
        })?;
        requests.extend(outcome.requests);
    }
    let rendered = ui.render();
    let params = |params: &std::collections::BTreeMap<String, Value>| {
        Json::Obj(
            params
                .iter()
                .map(|(k, v)| (k.clone(), v.to_json()))
                .collect(),
        )
    };
    if options.json {
        let requests = requests.iter().map(|r| {
            Json::Obj(vec![
                ("action".into(), Json::Str(r.action.clone())),
                ("params".into(), params(&r.params)),
            ])
        });
        return Ok(Json::Obj(vec![
            (
                "view".into(),
                Json::Arr(rendered.iter().map(RenderNode::to_json).collect()),
            ),
            ("requests".into(), Json::Arr(requests.collect())),
        ])
        .to_pretty());
    }
    let mut out = to_text(&rendered);
    for request in &requests {
        out += &format!(
            "\nWould request {} {} (not executed)\n",
            request.action,
            params(&request.params).to_compact()
        );
    }
    Ok(out)
}
