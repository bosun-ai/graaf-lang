use crate::{diagnostic::Diagnostic, request::Request};
use graaf::GraphSchema;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;

/// Register one or more graph types by their schema names.
///
/// Each type must implement `GraphSchema`, `Serialize` and `DeserializeOwned`.
/// The registry can be a constant shared by several language bindings.
///
/// # Examples
///
/// ```
/// use graaf::{Edge, GraphSchema, Node, NodeKind};
/// use graaf_bindings::{Registry, graphs};
/// use serde::{Deserialize, Serialize};
/// use serde_json::Value;
///
/// #[derive(GraphSchema, Serialize, Deserialize)]
/// struct Map {
///     #[graaf(nodes)] stops: Vec<Stop>,
///     #[graaf(edges)] routes: Vec<Route>,
/// }
/// #[derive(Node, Serialize, Deserialize)]
/// struct Stop {
///     #[graaf(id)] id: String,
///     #[graaf(kind)] kind: Place,
/// }
/// #[derive(NodeKind, Serialize, Deserialize)]
/// enum Place { Park }
/// #[derive(Edge, Serialize, Deserialize)]
/// struct Route {
///     #[graaf(from)] from: String,
///     #[graaf(to)] to: String,
/// }
///
/// const MAPS: Registry<1> = graphs![Map];
/// let reply = MAPS.call(r#"{"op":"parse","schema":"Map","source":"Map { lake: Park }"}"#);
/// let data: Value = serde_json::from_str(&reply)?;
/// assert_eq!(data["ok"]["stops"][0]["id"], "lake");
/// # Ok::<(), serde_json::Error>(())
/// ```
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
    /// Register a graph type under the name in its schema.
    ///
    /// The type must own its decoded values. Use [`crate::graphs!`] to
    /// register several types together.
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
    /// Create a registry from a fixed array of graph types.
    ///
    /// Choose unique schema names. [`Self::call`] rejects a request that
    /// matches more than one type.
    #[must_use]
    pub const fn new(types: [GraphType; N]) -> Self {
        Self(types)
    }

    /// Handle one JSON request and return `{"ok": ...}` or `{"error": ...}`.
    ///
    /// Use `schemas` to list names. For a particular `schema`, use `schema`
    /// to inspect it, `parse` or `expected` with a `source` string, or `format`
    /// with a `graph` value. Supplying `document` names the input for diagnostics.
    /// No operation opens a file.
    ///
    /// # Examples
    ///
    /// ```
    /// use graaf_bindings::Registry;
    /// use serde_json::Value;
    ///
    /// let registry = Registry::new([]);
    /// let reply = registry.call(r#"{"op":"schemas"}"#);
    /// assert_eq!(reply, r#"{"ok":[]}"#);
    ///
    /// let reply = registry.call(r#"{"op":"parse","schema":"Unknown","source":""}"#);
    /// let data: Value = serde_json::from_str(&reply)?;
    /// assert_eq!(data["error"]["path"], "schema");
    /// # Ok::<(), serde_json::Error>(())
    /// ```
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
