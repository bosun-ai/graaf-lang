use crate::{Change, Comparison, Edit, Policy, Status};
use graaf_analysis::Claim;
use std::fmt::{self, Display, Formatter};

impl Display for Comparison<'_> {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return out.write_str("no changes");
        }
        let mut lines = self.changes().iter().map(|c| c as &dyn Display).chain(
            self.policies()
                .iter()
                .filter(|p| p.changed())
                .map(|p| p as &dyn Display),
        );
        if let Some(first) = lines.next() {
            write!(out, "{first}")?;
        }
        for line in lines {
            write!(out, "\n{line}")?;
        }
        Ok(())
    }
}

impl Display for Change {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rename { from, to } => write!(out, "rename {from} -> {to}"),
            Self::Field {
                field,
                before,
                after,
            } => {
                let action = if before.is_none() {
                    "add"
                } else if after.is_none() {
                    "remove"
                } else {
                    "update"
                };
                write!(out, "{action} field {field}")
            }
            Self::Node { id, edit } => write!(out, "{edit} node {id}"),
            Self::Edge {
                from,
                to,
                kind,
                edit,
            } => {
                write!(out, "{edit} {from} -")?;
                if let Some(name) = kind {
                    write!(out, "{name}-")?;
                }
                write!(out, "> {to}")
            }
            Self::Reorder {
                collection,
                before_indices,
            } => write!(out, "reorder {collection} {before_indices:?}"),
        }
    }
}

impl Display for Edit {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Added { index, .. } => write!(out, "add [{index}]"),
            Self::Removed { index, .. } => write!(out, "remove [{index}]"),
            Self::Updated {
                before_index,
                after_index,
                ..
            } => write!(out, "update [{before_index} -> {after_index}]"),
        }
    }
}

impl Display for Policy<'_> {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        match self.claim {
            Claim::Acyclic => out.write_str("acyclic")?,
            Claim::Reachable { from, to } => write!(out, "{from} reaches {to}")?,
            Claim::Checkpoint { from, through, to } => {
                write!(out, "{from} through {through} to {to}")?;
            }
            Claim::Arrival { at, requires } => write!(out, "{at} requires {requires}")?,
        }
        write!(out, " ({} -> {})", self.before, self.after)
    }
}

impl Display for Status {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proven => out.write_str("proven"),
            Self::Unreachable => out.write_str("unreachable"),
            Self::Counterexample { nodes, .. } => {
                write!(out, "counterexample {}", nodes.join(" -> "))
            }
            Self::Unsupported { reason, .. } => write!(out, "unsupported {reason}"),
            Self::Invalid { reason, .. } => write!(out, "invalid {reason}"),
        }
    }
}
