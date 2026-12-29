use crate::diagnostic::Diagnostic;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;
use std::collections::BTreeMap;

/// Keep graph values in the input buffer until the host has chosen their type.
/// Raw values also preserve integer precision and the exact failing field.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request<'a> {
    pub op: String,
    pub schema: Option<String>,
    document: Option<String>,
    #[serde(borrow)]
    source: Option<&'a RawValue>,
    #[serde(borrow)]
    graph: Option<&'a RawValue>,
    #[serde(default, borrow)]
    args: BTreeMap<String, &'a RawValue>,
}

impl<'a> Request<'a> {
    /// Decode one complete JSON request and preserve its document name on failure.
    pub fn read(input: &'a str) -> Result<Self, Diagnostic> {
        let mut decoder = serde_json::Deserializer::from_str(input);
        let request: Self = serde_path_to_error::deserialize(&mut decoder).map_err(|error| {
            // Recover only the file name on a malformed envelope. Never deserialize
            // an unchecked graph a second time to produce an error.
            #[derive(Deserialize)]
            struct Context {
                document: String,
            }
            let file = serde_json::from_str::<Context>(input)
                .ok()
                .map(|context| context.document)
                .filter(|name| !name.is_empty());
            Diagnostic::caused_by(
                file.as_deref().unwrap_or("<request>"),
                &error.path().to_string(),
                error.into_inner(),
            )
        })?;
        decoder
            .end()
            .map_err(|error| Diagnostic::caused_by(request.document(), "$", error))?;
        Ok(request)
    }

    pub fn document(&self) -> &str {
        self.document
            .as_deref()
            .filter(|d| !d.is_empty())
            .unwrap_or("<memory>")
    }

    /// Report a request error at a field path in the named document.
    pub fn invalid(&self, path: &str, message: &str) -> Diagnostic {
        Diagnostic::new(self.document(), path, message)
    }

    pub fn argument<T: DeserializeOwned>(&mut self, name: &str) -> Result<T, Diagnostic> {
        let raw = match name {
            "graph" => self.graph.take(),
            "source" => self.source.take(),
            _ => self.args.remove(name),
        };
        let input = raw.map_or("null", RawValue::get);
        serde_path_to_error::deserialize(&mut serde_json::Deserializer::from_str(input)).map_err(
            |error| {
                let key = error.path().to_string();
                let path = match (name, key.as_str()) {
                    (_, "" | ".") => name.to_owned(),
                    ("graph", _) => key,
                    (_, field) if field.starts_with('[') => format!("{name}{field}"),
                    _ => format!("{name}.{key}"),
                };
                Diagnostic::caused_by(self.document(), &path, error.into_inner())
            },
        )
    }

    pub fn finish(&self) -> Result<(), Diagnostic> {
        if let Some(key) = self.args.keys().next() {
            return Err(self.invalid(key, "unknown argument for this operation"));
        }
        if self.graph.is_some() {
            return Err(self.invalid("graph", "unexpected graph for this operation"));
        }
        if self.source.is_some() {
            return Err(self.invalid("source", "unexpected source for this operation"));
        }
        Ok(())
    }

    pub fn reply(document: &str, value: &impl Serialize) -> Result<String, Diagnostic> {
        #[derive(Serialize)]
        struct Reply<'a, T> {
            ok: &'a T,
        }
        serde_json::to_string(&Reply { ok: value })
            .map_err(|error| Diagnostic::caused_by(document, "$", error))
    }
}
