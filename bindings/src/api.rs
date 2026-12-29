//! Print the package contract for the source generator.
mod rust_api;

fn main() -> Result<(), rust_api::Error> {
    let mut contract = graaf_packages::GRAPHS.contract();
    contract["rust_api"] = serde_json::json!(rust_api::read()?);
    println!("{contract}");
    Ok(())
}
