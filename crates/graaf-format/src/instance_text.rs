use super::{GraphInstance, PayloadValue};
use crate::print::{self, Chain};
use std::fmt::{self, Write};

impl PayloadValue<'_> {
    fn write<'a>(&self, text: &mut String, positional: impl FnOnce() -> Option<&'a str>) {
        match self {
            Self::Unit => {}
            Self::Scalar(value) => print::payload(text, value, false),
            Self::Record(entries) => {
                print::record(text, entries.iter().map(|(k, v)| (*k, v)), positional());
            }
        }
    }
}

impl fmt::Display for GraphInstance<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} {{", self.name())?;
        if let Some(entry) = self.entry() {
            writeln!(f, "    entry: {entry}")?;
        }
        let mut line = String::new();
        for node in self.nodes() {
            print::node_head(&mut line, node.id, true, node.kind);
            node.payload.write(&mut line, || self.positional(node.kind));
            writeln!(f, "{line}")?;
            line.clear();
        }
        let mut chain = Chain::default();
        for edge in self.edges() {
            let start = chain.start(&mut line, edge.from);
            print::named_arrow(&mut line, edge.kind, |line| {
                edge.payload.write(line, || None);
            });
            line.write_str(edge.to)?;
            chain.finish(&line, start, edge.to);
            f.write_str(&line)?;
            line.clear();
        }
        if !self.edges().is_empty() {
            writeln!(f)?;
        }
        writeln!(f, "}}")
    }
}
