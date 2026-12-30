//! Try a smaller line number against two code indexes.
use graaf::{
    Schema,
    diff::{SchemaChange, compare_schemas},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = include_str!("schema/codebase.schema.graaf");
    let next = text.replace("u32", "u8");
    let old = Schema::from_str_at("old.schema.graaf", text)?;
    let (new, ranges) = Schema::from_str_with_spans("new.schema.graaf", &next)?;

    let small = include_str!("schema/example.graaf");
    let large = small.replace("42", "420");
    let files = [("small.graaf", small), ("large.graaf", large.as_str())];
    let report = compare_schemas(&old, &new, files)?;
    for change in report.changes {
        if let SchemaChange::Updated {
            subject,
            before,
            after,
        } = change
        {
            println!("{subject}   {} → {}", before.value, after.value);
            let range = ranges[&after.path].clone();
            println!("new.schema.graaf   {}   bytes {range:?}", after.path);
        }
    }

    for (check, (file, source)) in report.documents.into_iter().zip(files) {
        check.before?;
        match check.after {
            Ok(()) => println!("{file}   accepted by both"),
            Err(error) => {
                let at = error.span();
                println!("{error}   bytes {at:?}   {}", &source[at.clone()]);
            }
        }
    }
    Ok(())
}
