use crate::{diagnostic::Diagnostic, request::Request};
use graaf::GraphSchema;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;

/// Register owned host types, including their Serde mappings and graph rules.
#[macro_export]
macro_rules! graphs {
    ($($graph:ty),+ $(,)?) => {
        $crate::Registry::new([$($crate::GraphType::of::<$graph>()),+])
    };
}

/// A host-supplied decoder, selected by its Graaf schema name.
pub struct GraphType {
    name: &'static str,
    run: fn(Request<'_>) -> Result<String, Diagnostic>,
}

impl GraphType {
    #[must_use]
    pub const fn of<G: GraphSchema + Serialize + DeserializeOwned>() -> Self {
        Self {
            name: G::SCHEMA.name,
            run: |request| request.execute::<G>(),
        }
    }
}

/// A fixed catalog. Only the host can select types or install graph policy.
pub struct Registry<const N: usize>([GraphType; N]);

impl<const N: usize> Registry<N> {
    #[must_use]
    pub const fn new(types: [GraphType; N]) -> Self {
        Self(types)
    }

    /// Accept one JSON request and return either `{"ok": ...}` or `{"error": ...}`.
    /// The document name is diagnostic context. No operation opens a file.
    #[must_use]
    pub fn call(&self, input: &str) -> String {
        self.dispatch(input)
            .unwrap_or_else(|error| json!({"error": error}).to_string())
    }

    fn dispatch(&self, input: &str) -> Result<String, Diagnostic> {
        let request = Request::read(input)?;
        if request.op == "schemas" {
            return Ok(json!({"ok": self.0.each_ref().map(|g| g.name).as_slice()}).to_string());
        }
        let mut matches = self
            .0
            .iter()
            .filter(|g| Some(g.name) == request.schema.as_deref());
        let Some(graph) = matches.next() else {
            return Err(request.invalid("schema", "expected a registered graph type"));
        };
        if matches.next().is_some() {
            return Err(request.invalid("schema", "ambiguous graph type"));
        }
        (graph.run)(request)
    }
}
