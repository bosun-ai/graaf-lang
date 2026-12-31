use crate::{diagnostic::Diagnostic, request::Request};
use graaf::GraphSchema;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;

/// Register one or more graph types by their schema names.
///
/// Each type must implement `GraphSchema`, `Serialize` and `DeserializeOwned`.
/// Its nodes and edges need `Serialize` and `DeserializeOwned` for individual
/// edits. With the `schema` feature, use `graphs![described; Map, Metro]`
/// to offer JSON Schema for types that also derive `schemars::JsonSchema`.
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
    (described; $($graph:ty),+ $(,)?) => {
        $crate::Registry::new([$($crate::GraphType::described::<$graph>()),+])
    };
    ($($graph:ty),+ $(,)?) => {
        $crate::Registry::new([$($crate::GraphType::of::<$graph>()),+])
    };
}

type Export = fn() -> serde_json::Value;

/// A host-supplied decoder, selected by its Graaf schema name.
pub struct GraphType {
    name: &'static str,
    #[cfg(feature = "generate")]
    describe: Option<fn(&mut schemars::SchemaGenerator) -> serde_json::Value>,
    run: fn(Request<'_>, Option<Export>) -> Result<String, Diagnostic>,
    pub(super) export: Option<Export>,
    #[cfg(feature = "cli")]
    pub(super) check: fn(&str, &str) -> Result<(), graaf::Error>,
}

impl GraphType {
    /// Register a graph type under the name in its schema.
    ///
    /// The type must own its decoded values. Use [`crate::graphs!`] to
    /// register several types together.
    #[must_use]
    pub const fn of<G>() -> Self
    where
        G: GraphSchema + Serialize + DeserializeOwned,
        G::Node: Serialize + DeserializeOwned,
        G::Edge: Serialize + DeserializeOwned,
    {
        Self {
            name: G::SCHEMA.name,
            run: |request, schema| request.execute::<G>(schema),
            export: None,
            #[cfg(feature = "cli")]
            check: |file, source| graaf::from_str_at::<G>(file, source).map(drop),
            #[cfg(feature = "generate")]
            describe: None,
        }
    }

    /// Register a type that can describe its data as JSON Schema.
    ///
    /// The `json_schema` operation returns the Serde shape and `x-graaf`
    /// rules. The reader still checks references and graph policies.
    #[cfg(feature = "schema")]
    #[must_use]
    pub const fn described<G>() -> Self
    where
        G: GraphSchema + Serialize + DeserializeOwned + schemars::JsonSchema,
        G::Node: Serialize + DeserializeOwned + schemars::JsonSchema,
        G::Edge: Serialize + DeserializeOwned + schemars::JsonSchema,
    {
        Self {
            export: Some(|| graaf_schemars::schema_for::<G>().into()),
            #[cfg(feature = "generate")]
            describe: Some(crate::api::describe::<G>),
            ..Self::of::<G>()
        }
    }
}

/// A fixed catalog. Only the host can select types or install graph policy.
pub struct Registry<const N: usize> {
    types: [GraphType; N],
    pub(super) schema_files: bool,
}

impl<const N: usize> Registry<N> {
    /// Create a registry from a fixed array of graph types.
    ///
    /// Choose unique schema names. [`Self::call`] rejects a request that
    /// matches more than one type. Schema documents are enabled by default.
    /// Call [`Self::registered_only`] to limit requests to the types in this catalog.
    #[must_use]
    pub const fn new(types: [GraphType; N]) -> Self {
        Self {
            types,
            schema_files: true,
        }
    }

    /// Accept graph operations only for types registered by the host.
    /// Use this if the caller must never supply its own schema.
    ///
    /// ```
    /// let registry = graaf_bindings::Registry::new([]);
    /// let request = r#"{"op":"schema_from_str_at","source":"Schema { name: \"Map\" Town: Unit }"}"#;
    /// assert!(registry.call(request).contains("Map"));
    /// let restricted = registry.registered_only();
    /// assert!(restricted.call(request).contains("expected a registered graph type"));
    /// ```
    #[must_use]
    pub const fn registered_only(mut self) -> Self {
        self.schema_files = false;
        self
    }

    /// List the registered schema names in the order supplied to [`graphs!`](crate::graphs).
    ///
    /// ```
    /// let empty = graaf_bindings::Registry::new([]);
    /// assert!(empty.schemas().is_empty());
    /// ```
    #[must_use]
    pub fn schemas(&self) -> [&'static str; N] {
        self.types.each_ref().map(|graph| graph.name)
    }

    /// Describe the functions, arguments, results and diagnostics of this registry.
    ///
    /// Package generators use this contract. Each schema registered with
    /// [`GraphType::described`] contributes its concrete graph, node and edge
    /// types. A type registered with [`GraphType::of`] has no generated interface.
    #[cfg(feature = "generate")]
    #[must_use]
    pub fn contract(&self) -> serde_json::Value {
        let mut types = schemars::generate::SchemaSettings::draft2020_12()
            .for_serialize()
            .into_generator();
        let graphs: Vec<_> = self
            .types
            .iter()
            .filter_map(|graph| {
                let describe = graph.describe?;
                Some(json!({"name": graph.name, "operations": describe(&mut types)}))
            })
            .collect();
        let mut contract = json!({
            "graphs": graphs,
            "diagnostic": types.subschema_for::<Diagnostic>(),
        });
        if self.schema_files {
            contract["schema_methods"] = crate::schema::describe(&mut types);
        }
        contract["$defs"] = types.take_definitions(true).into();
        contract
    }

    /// Handle one JSON request and return `{"ok": ...}` or `{"error": ...}`.
    ///
    /// Use `schemas` to list names. For a particular `schema`, use `schema`
    /// to inspect it, `parse` or `expected` with a `source` string, or `format`
    /// with a `graph` value. Pass additional named arguments in `args`,
    /// for example `{"op":"successors","schema":"Map","graph":...,"args":{"source_id":"lake"}}`.
    /// Supplying `document` names the input for diagnostics.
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
        if request.op == crate::api::CATALOG {
            request.finish()?;
            return Request::reply(request.document(), &self.schemas().as_slice());
        }
        if self.schema_files && request.schema.is_none() && request.op.starts_with("schema_") {
            return crate::schema::call(request);
        }
        let graph = self.resolve(request.document(), request.schema.as_deref())?;
        (graph.run)(request, graph.export)
    }

    pub(super) fn resolve(
        &self,
        document: &str,
        name: Option<&str>,
    ) -> Result<&GraphType, Diagnostic> {
        let mut matches = self.types.iter().filter(|g| Some(g.name) == name);
        let Some(graph) = matches.next() else {
            return Err(Diagnostic::new(
                document,
                "schema",
                "expected a registered graph type",
            ));
        };
        if matches.next().is_some() {
            return Err(Diagnostic::new(document, "schema", "ambiguous graph type"));
        }
        Ok(graph)
    }
}
