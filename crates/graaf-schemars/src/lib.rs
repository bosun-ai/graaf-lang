//! Export graph rules alongside the JSON Schema of your Rust data.
//!
//! Use [`schema_for`] for an editor or another consumer of JSON Schema.
//! The `x-graaf` extension records graph roles and rules. A JSON Schema
//! validator alone cannot resolve endpoints or check reachability.

mod interop;

pub use interop::schema_for;
