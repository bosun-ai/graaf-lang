//! Register the code index schema with Graaf’s command-line interface.

#[path = "../../examples/codebase/schema.rs"]
mod schema;

fn main() -> std::process::ExitCode {
    graaf_bindings::graphs![described; schema::Codebase]
        .registered_only()
        .run_cli()
}
