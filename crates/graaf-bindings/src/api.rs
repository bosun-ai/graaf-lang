use crate::{
    comparison::{self, Comparison, Rename},
    diagnostic::Diagnostic,
    document::{self, Edit, Located, Preview, Revision, Segment},
    expected::Expected,
    policy::{PolicyClaim, Verdict},
    queries::{IndexedLink, Link, Order, Path, Reachability, View},
    request::Request,
    vocabulary::{self, DeclaredMap, RequirementParts},
};
use graaf::{
    Analyze, Checked, Document, EdgeVariant, GraphSchema, Node, Outcomes, Requirement,
    Requirements, SchemaInfo, Violation,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) const CATALOG: &str = "schemas";

// The same signatures drive dispatch, input decoding, result typing and package generation.
// Queries additionally borrow a checked analysis view and accept an optional edge selection.
// The public name comes from the Rust owner. A few operations need a
// distinct request key because the private transport has one namespace.
macro_rules! operation {
    ($method:ident as $alias:ident) => {
        stringify!($alias)
    };
    ($method:ident) => {
        stringify!($method)
    };
}

macro_rules! operations {
    (
        |$g:ident, $file:ident, $schema:ident|
        $(#[doc = $doc:literal] $owner:ident::$method:ident $(as $alias:ident)? ($($key:ident: $arg:ty),*) -> $output:ty $run:block)*
        @queries |$view:ident|
        $(#[doc = $help:literal] $query:ident($($param:ident: $ty:ty),*) -> $result:ty $body:block)*
    ) => {
        impl Request<'_> {
            pub fn execute<$g>(mut self, $schema: Option<fn() -> Value>) -> Result<String, Diagnostic>
            where
                $g: GraphSchema + Serialize + DeserializeOwned,
                $g::Node: Serialize + DeserializeOwned,
                $g::Edge: Serialize + DeserializeOwned,
            {
                match self.op.as_str() {
                    $(operation!($method $(as $alias)?) => {
                        $(let $key: $arg = self.argument(stringify!($key))?;)*
                        self.finish()?;
                        let $file = self.document();
                        let result: $output = $run;
                        Self::reply($file, &result)
                    })*
                    $(stringify!($query))|* => {
                        let graph: $g = self.argument("graph")?;
                        let checked = Checked::new(graph)
                            .map_err(|error| Diagnostic::rule(self.document(), error))?;
                        self.query(&checked)
                    }
                    _ => Err(self.invalid("op", "unknown graph operation")),
                }
            }

            pub(crate) fn query<$g: GraphSchema>(
                mut self, checked: &Checked<$g>,
            ) -> Result<String, Diagnostic> {
                match self.op.as_str() {
                    $(stringify!($query) => {
                        $(let $param: $ty = self.argument(stringify!($param))?;)*
                        let selection = self.argument("selection")?;
                        self.finish()?;
                        let rule = |e| Diagnostic::rule(self.document(), e);
                        let $view = View::new(checked, selection).map_err(rule)?;
                        let run = || -> Result<$result, Violation> { Ok($body) };
                        Self::reply(self.document(), &run().map_err(rule)?)
                    })*
                    _ => Err(self.invalid("query", "unknown graph query")),
                }
            }
        }

        #[cfg(feature = "generate")]
        pub(crate) fn describe<$g>(types: &mut schemars::SchemaGenerator) -> Value
        where
            $g: GraphSchema + schemars::JsonSchema,
            $g::Node: schemars::JsonSchema,
            $g::Edge: schemars::JsonSchema,
        {
            use serde_json::json;
            Value::Array(vec![
                json!({
                    "name": CATALOG,
                    "rust": "Registry::schemas",
                    "doc": "List the graph schemas registered by this host.",
                    "args": [],
                    "result": types.subschema_for::<Vec<String>>(),
                }),
                $(json!({
                    "name": operation!($method $(as $alias)?),
                    "rust": concat!(stringify!($owner), "::", stringify!($method)),
                    "doc": $doc.trim(),
                    "args": [$([stringify!($key), types.subschema_for::<$arg>()]),*],
                    "result": types.subschema_for::<$output>(),
                }),)*
                $(json!({
                    "name": stringify!($query),
                    "rust": concat!("Analysis::", stringify!($query)),
                    "doc": $help.trim(),
                    "args": [["graph", types.subschema_for::<$g>()], $([stringify!($param), types.subschema_for::<$ty>()],)* ["selection", types.subschema_for::<Option<Vec<usize>>>()]],
                    "result": types.subschema_for::<$result>(),
                }),)*
            ])
        }
    };
}

operations! {
    |G, file, json_schema|
    /// Return the registered vocabulary, field names and rules without reading a graph.
    graaf::schema_for as schema() -> SchemaInfo { G::SCHEMA }
    /// Return the JSON Schema for the serialized graph, including its x-graaf rules.
    graaf_schemars::schema_for as json_schema() -> BTreeMap<String, Value> {
        let export = json_schema.ok_or_else(|| Diagnostic::new(file, "schema", "this host has no JSON Schema"))?;
        let Value::Object(object) = export() else {
            return Err(Diagnostic::new(file, "schema", "expected a JSON Schema object"));
        };
        object.into_iter().collect()
    }
    /// Check whether a name can be written as one Graaf identifier.
    graaf_schema::is_identifier(name: String) -> bool { graaf_schema::is_identifier(&name) }
    /// Resolve a field name or alias to its compact declaration, if it has one.
    FieldSet::resolve as resolve_field(field: String) -> Option<DeclaredMap> { G::SCHEMA.fields.resolve(&field).map(Into::into) }
    /// Check whether metadata would overwrite a required part of a field declaration.
    Declaration::is_reserved(field: String, key: String) -> bool {
        let map = G::SCHEMA.fields.resolve(&field).ok_or_else(|| Diagnostic::new(file, "field", "expected a declaration map"))?;
        map.declaration.is_reserved(&key)
    }
    /// Check whether an arrow may leave a node of this kind.
    EdgeVariant::accepts_source(kind: String, source_kind: String) -> bool {
        vocabulary::arrow(&G::SCHEMA, file, &kind)?.accepts_source(&source_kind)
    }
    /// Check whether an arrow may enter a node of this kind.
    EdgeVariant::accepts_target(kind: String, target_kind: String) -> bool {
        vocabulary::arrow(&G::SCHEMA, file, &kind)?.accepts_target(&target_kind)
    }
    /// Check whether a named arrow can use the source.kind spelling.
    EdgeVariant::supports_dot(kind: String) -> bool { vocabulary::arrow(&G::SCHEMA, file, &kind)?.supports_dot() }
    /// Check a named arrow's endpoint constraints. Check the full graph for host-specific rules.
    EdgeVariant::check as check_endpoints(kind: String, source_kind: String, target_kind: String) -> &'static EdgeVariant {
        let arrow = vocabulary::arrow(&G::SCHEMA, file, &kind)?;
        arrow.check(&source_kind, &target_kind, G::SCHEMA.port.unwrap_or("kind")).map_err(|e| Diagnostic::rule(file, e))?;
        arrow
    }
    /// List arrows compatible with the endpoint kinds known so far. Omit a kind to leave it open.
    SchemaInfo::suggest_edges(source_kind: Option<String>, target_kind: Option<String>) -> Vec<&'static EdgeVariant> {
        G::SCHEMA.suggest_edges(source_kind.as_deref(), target_kind.as_deref()).collect()
    }
    /// Suggest what can follow the text up to the cursor. An absent result means no suggestion.
    graaf::expected(source: String) -> Option<Expected<'_>> {
        graaf::expected::<G>(&source).map(Into::into)
    }
    /// Read a graph with reference and policy checks. The selected schema must match the header.
    graaf::from_str as parse(source: String) -> G {
        graaf::from_str_at::<G>(file, &source).map_err(|error| Diagnostic::syntax(file, error))?.into_inner()
    }
    /// Read a graph with a source map. All ranges count UTF-8 bytes and exclude the end.
    graaf::from_str_with_spans as parse_with_spans(source: String) -> Located<G> {
        let doc = Document::<G>::parse(file, source).map_err(Diagnostic::edit)?;
        Revision::from(doc).located
    }
    /// Look up a key, group or type declaration at its starting UTF-8 byte offset.
    graaf_format::with_syntax as syntax_at(source: String, index: usize) -> document::Token {
        document::token::<G>(file, &source, index)?
    }
    /// Return the graph after rechecking the caller's changes.
    Checked::new as check(graph: G) -> G {
        Checked::new(graph).map_err(|e| Diagnostic::rule(file, e))?.into_inner()
    }
    /// Find UTF-8 byte ranges for the arrows of a path in this source revision.
    Path::edge_spans(source: String, edges: Vec<usize>) -> Vec<[usize; 2]> {
        let doc = Document::<G>::parse(file, source).map_err(Diagnostic::edit)?;
        document::edge_spans(file, &doc, &edges)?
    }
    /// Return the node ID at a zero-based position or no ID for a missing position.
    Checked::node_at(graph: G, index: usize) -> Option<String> {
        let checked = Checked::new(graph).map_err(|e| Diagnostic::rule(file, e))?;
        checked.graph().nodes().get(index).map(|node| node.id().to_owned())
    }
    /// Look up the original target and arrow positions from a node position.
    Checked::links_from(graph: G, position: usize) -> Vec<IndexedLink> {
        let checked = Checked::new(graph).map_err(|e| Diagnostic::rule(file, e))?;
        checked.node_at(position).into_iter()
            .flat_map(|node| checked.links_from(node))
            .map(|link| IndexedLink { node: link.node.index(), edge: link.edge.index() })
            .collect()
    }
    /// Write formatted Graaf text after checking the graph. Use an edit to keep comments.
    graaf::to_string as format(graph: G) -> String {
        let checked = Checked::new(graph).map_err(|e| Diagnostic::rule(file, e))?;
        graaf::to_string(checked.graph()).map_err(|e| Diagnostic::syntax(file, e))?
    }
    /// Format one node declaration without surrounding indentation.
    graaf_format::node_text(node: G::Node) -> String {
        graaf_format::node_text::<G>(&node).map_err(|e| Diagnostic::syntax(file, e))?
    }
    /// Format a single arrow with its endpoints and metadata.
    graaf_format::edge_text(edge: G::Edge) -> String {
        graaf_format::edge_text::<G>(&edge).map_err(|e| Diagnostic::syntax(file, e))?
    }
    /// Write a literal value using Graaf string escaping and record syntax.
    graaf_format::data_text(value: Value) -> String { graaf_format::data_text(&value) }
    /// Apply changes together against the original text. A failure returns no partial document.
    Document::edit(source: String, edits: Vec<Edit<G::Node, G::Edge>>) -> String {
        document::apply::<G>(file, source, &edits).map_err(Diagnostic::edit)?.into_parts().0
    }
    /// Check all changes together and return the new document with its graph and byte ranges.
    Edit::apply(source: String, edits: Vec<Edit<G::Node, G::Edge>>) -> Revision<G> {
        document::apply::<G>(file, source, &edits).map_err(Diagnostic::edit)?.into()
    }
    /// Preview a replacement graph. Review the text before saving if is_rewrite is true.
    Document::preview(source: String, graph: G) -> Preview {
        let doc = Document::<G>::parse(file, source).map_err(Diagnostic::edit)?;
        doc.preview(&graph).map_err(Diagnostic::edit)?.into()
    }
    /// Encode literal keys and list indices as a single source map path.
    Segment::path as field_path(parts: Vec<Segment>) -> String {
        graaf::Segment::path(&document::segments(&parts))
    }
    /// Append a literal key or index and return the resulting path.
    Segment::push(segment: Segment, path: String) -> String {
        let mut path = path;
        segment.borrowed().push(&mut path);
        path
    }
    /// Check whether this segment ends a field path.
    Segment::ends(segment: Segment, path: String) -> bool {
        segment.borrowed().ends(&path)
    }
    /// Read one checked requirement for use as a scalar or in a conjunction.
    Requirements::from_str as requirements(value: String) -> Requirements {
        value.parse::<Requirements>().map_err(|e| Diagnostic::rule(file, e))?
    }
    /// Make a checked node.outcome reference from two Graaf identifiers.
    Requirement::new as requirement(node: String, outcome: String) -> Requirement {
        Requirement::new(&node, &outcome).map_err(|e| Diagnostic::rule(file, e))?
    }
    /// Split a checked requirement into its node ID and outcome name.
    Requirement::from_str as requirement_parts(reference: Requirement) -> RequirementParts<'_> { (&reference).into() }
    /// List possible results for each arrow. An unknown result is null and a structural link has no results.
    GraphSchema::outcomes(graph: G) -> Vec<Option<Vec<&'static str>>> {
        let checked = Checked::new(graph).map_err(|e| Diagnostic::rule(file, e))?;
        checked.graph().outcomes().map_err(|e| Diagnostic::rule(file, e))?.into_iter().map(|value| match value {
            Outcomes::Unknown => None,
            Outcomes::One(name) => Some(vec![name]),
            Outcomes::AnyOf(names) => Some(names.to_vec()),
        }).collect()
    }
    /// Count the bytes used by the Rust adjacency index for this graph.
    Checked::index_bytes(graph: G) -> usize {
        Checked::new(graph).map_err(|e| Diagnostic::rule(file, e))?.index_bytes()
    }
    /// Find a tree that reaches every node from the root ID. A disconnected node is an error.
    Checked::reachability_from(graph: G, root: String) -> Reachability {
        let rule = |error| Diagnostic::rule(file, error);
        let checked = Checked::new(graph).map_err(rule)?;
        let start = checked.analysis().node(&root).map_err(rule)?;
        let tree = checked.reachability_from(start.index()).map_err(rule)?;
        Reachability { tree_edges: tree.tree_edges }
    }
    /// Check a reachability certificate against the current graph and root ID.
    Reachability::verify as verify_reachability(graph: G, root: String, tree: Reachability) -> bool {
        let rule = |error| Diagnostic::rule(file, error);
        let checked = Checked::new(graph).map_err(rule)?;
        let start = checked.analysis().node(&root).map_err(rule)?;
        graaf::Reachability { tree_edges: tree.tree_edges }.verify(checked.graph(), start.index())
    }
    /// Compare checked revisions. Supply ID renames explicitly and ask the same policy questions of both graphs.
    diff::compare(graph: G, after: G, renames: Option<Vec<Rename>>, claims: Option<Vec<PolicyClaim>>) -> Comparison<'_> {
        comparison::compare(file, graph, after, renames.as_deref().unwrap_or_default(), claims.as_deref().unwrap_or_default())?
    }
    /// Pair nodes by a unique string at a JSON pointer such as /meta/key in each node.
    diff::compare_by(graph: G, after: G, identity: String) -> Comparison<'static> {
        comparison::compare_by(file, graph, after, &identity)?
    }

    @queries |view|
    /// Look up the zero-based declaration position of a node ID.
    node(id: String) -> usize { view.analysis.node(&id)?.index() }
    /// List outgoing arrows in source order. Parallel arrows keep separate indices.
    successors(source_id: String) -> Vec<Link<'_>> { view.links(view.analysis.successors(view.analysis.node(&source_id)?)) }
    /// List incoming arrows in source order, including their original indices.
    predecessors(target: String) -> Vec<Link<'_>> { view.links(view.analysis.predecessors(view.analysis.node(&target)?)) }
    /// List all nodes reachable from the starting ID, including the start.
    reachable_from(start: String) -> Vec<&'_ str> { view.ids(&view.analysis.reachable_from(view.analysis.node(&start)?)) }
    /// Find a shortest path between two node IDs. The result is absent if no path exists.
    shortest_path(start: String, target: String) -> Option<Path<'_>> {
        view.analysis.shortest_path(view.analysis.node(&start)?, view.analysis.node(&target)?).map(|p| view.path(&p))
    }
    /// Check whether the target is reachable and every path from the start visits the checkpoint.
    dominates(start: String, checkpoint: String, target: String) -> bool {
        view.analysis.dominates(view.analysis.node(&start)?, view.analysis.node(&checkpoint)?, view.analysis.node(&target)?)
    }
    /// List simple paths up to the requested length and count. Each path visits a node at most once.
    simple_paths(start: String, target: String, max_edges: usize, limit: usize) -> Vec<Path<'_>> {
        view.analysis.simple_paths(view.analysis.node(&start)?, view.analysis.node(&target)?, max_edges, limit).map(|p| view.path(&p)).collect()
    }
    /// List depth-first back edges by index. Visit the root first, then the remaining components.
    back_edges(root: String) -> Vec<usize> {
        view.analysis.back_edges(view.analysis.node(&root)?).iter().map(|e| e.index()).collect()
    }
    /// Return one directed cycle, or no path when the graph is acyclic.
    cycle() -> Option<Path<'_>> { view.analysis.cycle().map(|p| view.path(&p)) }
    /// Return every node in topological order or a cycle and the field where it closes.
    topological_order() -> Order<'_> { view.order() }
    /// Group nodes that can reach one another. Isolated nodes form their own groups.
    strongly_connected_components() -> Vec<Vec<&'_ str>> {
        view.analysis.strongly_connected_components().iter().map(|group| view.ids(group)).collect()
    }
    /// Return a policy decision with evidence or a counterexample. Arrival claims require the full graph.
    prove(claim: PolicyClaim) -> Verdict<'_> { view.prove(&claim)? }
}
