//! Make the repository guides available to Maturin in the Python package.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=../docs");
    if env::var_os("CARGO_FEATURE_PYTHON").is_none() {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR"));
    for entry in fs::read_dir("../docs").expect("read ../docs") {
        let file = entry.expect("read a guide in ../docs");
        let path = file.path();
        if path.extension().is_some_and(|ext| ext == "md") {
            fs::copy(&path, out.join(file.file_name()))
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}
