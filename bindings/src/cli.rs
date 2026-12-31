//! Check a file with the same graph types as the installed language packages.

fn main() -> std::process::ExitCode {
    graaf_packages::GRAPHS.run_cli()
}
