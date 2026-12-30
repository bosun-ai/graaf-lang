use super::{GraphInstance, PayloadValue};
use crate::print::{self, Chain};
use std::fmt::{self, Write};

impl PayloadValue<'_> {
    fn write(&self, text: &mut String) {
        match self {
            Self::Unit => {}
            Self::Scalar(value) => print::payload(text, value, false),
            Self::Record(entries) => {
                text.push(' ');
                print::fields(text, entries.iter().map(|(k, v)| (*k, v)), 1);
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
            node.payload.write(&mut line);
            writeln!(f, "{line}")?;
            line.clear();
        }
        let mut chain = Chain::default();
        for edge in self.edges() {
            let start = chain.start(&mut line, edge.from);
            print::named_arrow(&mut line, edge.kind, |line| edge.payload.write(line));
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
