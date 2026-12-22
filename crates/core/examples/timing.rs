//! Measures compile, update and render times for the conformance fixtures.
//!
//! Run with `cargo run --release -p interactive-ui-core --example timing`.
//! Results describe one machine; record the hardware and revision with them.

use interactive_ui_core::{compile, Catalog, Compiler, Event, Instance, Limits, Recovery, Value};
use std::time::Instant;

const RUNS: usize = 2_000;

fn report(what: &str, mut run: impl FnMut()) {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let started = Instant::now();
            run();
            started.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let at = |q: f64| times[((RUNS - 1) as f64 * q) as usize];
    println!(
        "{what:<44} p50 {:>8.1} µs   p95 {:>8.1} µs   p99 {:>8.1} µs",
        at(0.50),
        at(0.95),
        at(0.99)
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (catalog, limits) = (Catalog::standard(), Limits::default());
    for name in ["memory-calculator", "what-if", "language"] {
        let path = format!(
            "{}/../../conformance/valid/{name}.iui",
            env!("CARGO_MANIFEST_DIR")
        );
        let source = std::fs::read_to_string(path)?;
        println!("{name}: {} bytes of source", source.len());
        report("  compile", || {
            let _ = std::hint::black_box(compile(&source, &catalog, &limits));
        });
        report("  compile, streamed 4 bytes at a time", || {
            let mut compiler = Compiler::new(catalog.clone(), limits.clone(), Recovery::Substitute);
            for chunk in source.as_bytes().chunks(4) {
                let _ = std::hint::black_box(compiler.push_bytes(chunk));
            }
            let _ = std::hint::black_box(compiler.end());
        });
        let document = compile(&source, &catalog, &limits)?;
        let mut ui = Instance::new(document, catalog.clone(), limits.clone(), "timing", 1);
        if name == "memory-calculator" {
            let mut services = 1;
            report("  one slider change, then render", || {
                services = services % 80 + 1;
                let event = Event::Input {
                    node: "$2".into(),
                    value: Value::Int(services),
                };
                let _ = std::hint::black_box(ui.dispatch(&event));
                std::hint::black_box(ui.render());
            });
        }
    }
    Ok(())
}
