use graaf_packages::GRAPHS;
use std::io::{self, Write};

#[derive(Debug, thiserror::Error)]
enum StreamError {
    #[error("<stdin>: $: cannot read the graph request")]
    Read(#[source] io::Error),
    #[error("<stdout>: $: cannot send the graph response")]
    Write(#[source] io::Error),
}

fn main() -> Result<(), StreamError> {
    let input = io::read_to_string(io::stdin().lock()).map_err(StreamError::Read)?;
    io::stdout()
        .lock()
        .write_all(GRAPHS.call(&input).as_bytes())
        .map_err(StreamError::Write)
}
