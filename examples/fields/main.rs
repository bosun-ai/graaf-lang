//! Read a graph with a typed map or print the schema used by editors.
mod schema;

use schema::Calibration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let checked = match std::env::args_os().nth(1) {
        Some(name) if name == "--schema" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&graaf_schemars::schema_for::<Calibration>())?
            );
            return Ok(());
        }
        Some(name) => graaf::from_file::<Calibration>(name)?,
        None => graaf::from_str_at::<Calibration>(
            "calibration.graaf",
            include_str!("calibration.graaf"),
        )?,
    };
    print!("{}", graaf::to_string(checked.graph())?);
    Ok(())
}
