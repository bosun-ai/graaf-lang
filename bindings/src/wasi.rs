//! Read one JSON graph request from standard input and write the response.
//!
//! Go and Ruby both run this executable as a WASI module.

use graaf_packages::GRAPHS;
use std::io::{self, Write};

/// An I/O failure that prevents a request or its JSON reply from reaching the host.
#[derive(Debug, thiserror::Error)]
enum StreamError {
    /// The request could not be read as UTF-8.
    #[error("<stdin>: $: cannot read the graph request")]
    Read(#[source] io::Error),
    /// The host did not receive the complete response.
    #[error("<stdout>: $: cannot send the graph response")]
    Write(#[source] io::Error),
}

/// Handle a single request. Graph errors travel in the JSON reply.
fn main() -> Result<(), StreamError> {
    let input = io::read_to_string(io::stdin().lock()).map_err(StreamError::Read)?;
    io::stdout()
        .lock()
        .write_all(GRAPHS.call(&input).as_bytes())
        .map_err(StreamError::Write)
}
