use crate::{Registry, diagnostic::Diagnostic};
use clap::Parser;
use serde_json::json;
use std::{fs, path::PathBuf, process::ExitCode};

/// Check Graaf files and inspect the graph types built into this program.
#[derive(Parser)]
#[command(version)]
enum Command {
    /// Check a file against a registered graph type.
    Check {
        /// Write the result and diagnostic byte ranges as JSON.
        #[arg(long)]
        json: bool,
        /// Require this type instead of letting the file choose it.
        #[arg(long)]
        schema: Option<String>,
        file: PathBuf,
    },
    /// Print JSON Schema with the graph rules for one registered type.
    Schema { name: String },
    /// List registered graph types.
    Schemas,
}

impl<const N: usize> Registry<N> {
    /// Run `check`, `schema` or `schemas` with this program's arguments.
    ///
    /// Register the same types your application reads. `check` runs the
    /// Rust reader and graph checks directly. `schema` requires a type
    /// registered with [`graphs![described; ...]`](crate::graphs).
    ///
    /// ```no_run
    /// use graaf_bindings::Registry;
    /// use std::process::ExitCode;
    ///
    /// fn main() -> ExitCode {
    ///     // Replace the empty list with your graph types.
    ///     Registry::new([]).run_cli()
    /// }
    /// ```
    ///
    /// Return zero on success, one on a graph or schema error and two on
    /// a file error. Clap handles help and usage errors before dispatch.
    #[must_use = "return the exit code from main so callers can detect failed checks"]
    pub fn run_cli(&self) -> ExitCode {
        match Command::parse() {
            Command::Schemas => {
                for name in self.schemas() {
                    println!("{name}");
                }
            }
            Command::Schema { name } => {
                let schema = self.resolve(&name, Some(&name)).and_then(|graph| {
                    graph.export.ok_or_else(|| {
                        Diagnostic::new(&name, "schema", "this host has no JSON Schema")
                    })
                });
                match schema {
                    Ok(export) => println!("{:#}", export()),
                    Err(error) => return error.report("", false, 1),
                }
            }
            Command::Check { json, schema, file } => {
                let document = file.to_string_lossy();
                let source = match fs::read_to_string(&file) {
                    Ok(source) => source,
                    Err(error) => {
                        return Diagnostic::caused_by(&document, "$", error).report("", json, 2);
                    }
                };
                if let Err(error) = self.check_document(&document, &source, schema.as_deref()) {
                    return error.report(&source, json, 1);
                }
                if json {
                    println!("{}", json!({"ok":true}));
                } else {
                    println!("{document} OK");
                }
            }
        }
        ExitCode::SUCCESS
    }

    fn check_document(
        &self,
        document: &str,
        source: &str,
        schema: Option<&str>,
    ) -> Result<(), Diagnostic> {
        let diagnostic = |error| Diagnostic::syntax(document, error);
        let graph = if schema.is_some() {
            self.resolve(document, schema)?
        } else {
            let span = graaf::graph_name_span(source).map_err(diagnostic)?;
            self.resolve(document, Some(&source[span.clone()]))
                .map_err(|error| error.at(span))?
        };
        (graph.check)(document, source).map_err(diagnostic)
    }
}
