//! Run with an optional .graaf file, or --bypass to see a failing route.
mod schema;

use schema::Release;
use std::process::ExitCode;

fn main() -> ExitCode {
    let source = include_str!("release.graaf");
    let result = match std::env::args_os().nth(1) {
        Some(name) if name == "--bypass" => graaf::from_str_at::<Release>(
            "bypass.graaf",
            &source.replace("-> explain", "-> explain -> build"),
        ),
        Some(name) => graaf::from_file::<Release>(name),
        None => graaf::from_str_at::<Release>("release.graaf", source),
    };
    match result {
        Ok(checked) => {
            for step in &checked.graph().steps {
                if let Some(result) = &step.requirement {
                    println!("{} requires {result} on every arrival", step.id);
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
