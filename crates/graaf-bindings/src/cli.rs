use crate::{Registry, diagnostic::Diagnostic};
use clap::Parser;
use graaf::Schema;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

/// Check Graaf files and inspect the graph types built into this program.
#[derive(Parser)]
#[command(version)]
enum Command {
    /// Check a graph or a project schema.
    Check {
        /// Write the result and diagnostic byte ranges as JSON.
        #[arg(long)]
        json: bool,
        /// Require this type instead of letting the file choose it.
        #[arg(long)]
        schema: Option<String>,
        /// Read the graph using this local Graaf schema or JSON definition.
        #[arg(long, conflicts_with = "schema")]
        schema_file: Option<PathBuf>,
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
    /// Rust reader and graph checks directly. Use [`Self::registered_only`]
    /// to disable file schemas. `schema` requires a type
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
            Command::Check {
                json,
                schema,
                schema_file,
                file,
            } => {
                if let Err(code) =
                    self.check_file(&file, json, schema.as_deref(), schema_file.as_deref())
                {
                    return code;
                }
                if json {
                    println!("{}", json!({"ok":true}));
                } else {
                    println!("{} OK", file.display());
                }
            }
        }
        ExitCode::SUCCESS
    }

    fn check_file(
        &self,
        file: &Path,
        json: bool,
        registered: Option<&str>,
        schema_file: Option<&Path>,
    ) -> Result<(), ExitCode> {
        let Some(path) = schema_file else {
            return read(file, json, |document, source| {
                self.check_document(document, source, registered)
            });
        };
        if !self.schema_files {
            return Err(Diagnostic::new(
                &path.to_string_lossy(),
                "schema",
                "schema files are disabled by this host",
            )
            .report("", json, 1));
        }
        let schema = read(path, json, compile)?;
        read(file, json, |document, source| {
            schema
                .parse(document, source)
                .map(drop)
                .map_err(|error| Diagnostic::syntax(document, error))
        })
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
            if self.schema_files && is_json(document) {
                return compile(document, source).map(drop);
            }
            let span = graaf::graph_name_span(source).map_err(diagnostic)?;
            let name = &source[span.clone()];
            if self.schema_files
                && name == graaf::schema_for!(graaf::SchemaDefinition).name
                && !self.schemas().contains(&name)
            {
                return compile(document, source).map(drop);
            }
            self.resolve(document, Some(name))
                .map_err(|error| error.at(span))?
        };
        (graph.check)(document, source).map_err(diagnostic)
    }
}

fn is_json(document: &str) -> bool {
    Path::new(document)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

fn compile(document: &str, source: &str) -> Result<Schema, Diagnostic> {
    if is_json(document) {
        Schema::from_json_at(document, source)
    } else {
        Schema::from_str_at(document, source)
    }
    .map_err(|error| Diagnostic::syntax(document, error))
}

// Keep a diagnostic paired with the file whose byte ranges it describes.
fn read<T>(
    path: &Path,
    json: bool,
    check: impl FnOnce(&str, &str) -> Result<T, Diagnostic>,
) -> Result<T, ExitCode> {
    let document = path.to_string_lossy();
    let source = fs::read_to_string(path)
        .map_err(|error| Diagnostic::caused_by(&document, "$", error).report("", json, 2))?;
    check(&document, &source).map_err(|error| error.report(&source, json, 1))
}
