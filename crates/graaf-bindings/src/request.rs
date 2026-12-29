use crate::diagnostic::Diagnostic;
use graaf::{Checked, Expected, GraphSchema};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{json, value::RawValue};
use std::borrow::Cow;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request<'a> {
    pub op: String,
    pub schema: Option<String>,
    document: Option<String>,
    #[serde(borrow)]
    source: Option<Cow<'a, str>>,
    #[serde(borrow)]
    graph: Option<&'a RawValue>,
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

    fn document(&self) -> &str {
        self.document
            .as_deref()
            .filter(|d| !d.is_empty())
            .unwrap_or("<memory>")
    }

    /// Report a request error at a field path in the named document.
    pub fn invalid(&self, path: &str, message: &str) -> Diagnostic {
        Diagnostic::new(self.document(), path, message)
    }

    fn source(&self) -> Result<&str, Diagnostic> {
        self.source
            .as_deref()
            .ok_or_else(|| self.invalid("source", "expected Graaf text"))
    }

    /// Run the selected operation with the registered type and encode its success response.
    pub fn execute<G: GraphSchema + Serialize + DeserializeOwned>(
        self,
    ) -> Result<String, Diagnostic> {
        let file = self.document();
        match self.op.as_str() {
            "schema" => self.reply(&G::SCHEMA),
            "parse" => {
                let checked = graaf::from_str_at::<G>(file, self.source()?)
                    .map_err(|error| Diagnostic::syntax(file, error))?;
                self.reply(checked.graph())
            }
            "format" => {
                let raw = self
                    .graph
                    .ok_or_else(|| self.invalid("graph", "expected graph data"))?;
                let graph: G = serde_path_to_error::deserialize(
                    &mut serde_json::Deserializer::from_str(raw.get()),
                )
                .map_err(|error| {
                    Diagnostic::caused_by(file, &error.path().to_string(), error.into_inner())
                })?;
                let checked = Checked::new(graph).map_err(|error| Diagnostic::rule(file, error))?;
                let text = graaf::to_string(checked.graph())
                    .map_err(|error| Diagnostic::syntax(file, error.in_document(file.as_ref())))?;
                self.reply(&text)
            }
            "expected" => {
                let hint = match graaf::expected::<G>(self.source()?) {
                    Some(Expected::NodeKind { field: Some(name) }) => {
                        json!({"kind":"nodeKind","field":name})
                    }
                    Some(Expected::NodeKind { field: None }) => json!({"kind":"nodeKind"}),
                    Some(Expected::Requirement(ids)) => json!({"kind":"requirement","nodes":ids}),
                    Some(Expected::Outcome) => json!({"kind":"outcome"}),
                    Some(Expected::EdgeKind(names)) => json!({"kind":"edgeKind","names":names}),
                    Some(Expected::Outcomes(names)) => json!({"kind":"outcome","names":names}),
                    Some(Expected::Port) => json!({"kind":"port"}),
                    Some(Expected::FieldType(field)) => json!({"kind":"fieldType","field":field}),
                    Some(Expected::Key { path, excluded }) => {
                        json!({"kind":"key","path":path,"excluded":excluded})
                    }
                    Some(Expected::Value(path)) => json!({"kind":"value","path":path}),
                    None => serde_json::Value::Null,
                };
                self.reply(&hint)
            }
            _ => Err(self.invalid("op", "unknown graph operation")),
        }
    }

    fn reply(&self, value: &impl Serialize) -> Result<String, Diagnostic> {
        #[derive(Serialize)]
        struct Reply<'a, T> {
            ok: &'a T,
        }
        serde_json::to_string(&Reply { ok: value })
            .map_err(|error| Diagnostic::caused_by(self.document(), "$", error))
    }
}
