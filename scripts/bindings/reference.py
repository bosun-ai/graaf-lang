"""Show each portable Rust call under its actual owner in the package."""

from contract import camel, edit_name, pascal, summary

# These operations use existing checked data or local I/O. All remaining
# callable methods come from Rust's operation list and Edit enum.
LOCAL = set("""
graaf::from_str_at graaf::from_file graaf::to_writer Schema::load Schema::definition Schema::name
Analyze::analysis GraphInstance::checked Analysis::select Checked::graph Checked::node_indices
Checked::edge_indices Checked::outgoing Document::parse Document::checked
Document::source Document::locations Document::has_comments Document::into_parts
Document::edge Document::syntax Preview::is_rewrite Preview::source
Syntax::declaration Syntax::group_key Syntax::key_for Requirement::node
Requirement::port diff::Comparison::changes diff::Comparison::policies
diff::Comparison::is_empty diff::Policy::changed
""".split())

# These Rust accessors are fields or values in the other languages.
VALUES = set("""
PayloadValue::get GraphInstance::outgoing
GraphInstance::name GraphInstance::entry GraphInstance::nodes GraphInstance::edges
Checked::into_inner GraphSchema::entry GraphSchema::nodes GraphSchema::edges
Node::id Node::requirement Node::requirements Edge::source_id Edge::target_id
NodeIndex::index EdgeIndex::index Path::nodes Path::edges Cycle::witness
Error::document Error::path Error::span Error::route Error::conflict diff::Error::path
""".split())

# Host implementation hooks, registration, diagnostics and native Rust integrations.
HOST = set("""
Registry::registered_only SchemaDefinition::from_record CompiledSchema::definition CompiledSchema::endpoints
Endpoints::accepts Tag::field Tag::name Tag::payload Tag::positional Tag::supports_dot
Vocabulary::accepts Vocabulary::arrow Vocabulary::edge_names Vocabulary::kind Vocabulary::name GraphSchema::rules
graaf_contracts::check graaf_contracts::query
Checked::to_petgraph GraphSchema::check_edge GraphSchema::edge_key
Edge::missing_kind Edge::variant Edge::port EdgeKind::missing EdgeKind::port EdgeKind::variant
Node::kind_name NodeKind::kind_name EdgeVariant::described EdgeVariant::new
FieldSet::named SchemaInfo::check_kinds GraphType::described GraphType::of Registry::new
Registry::call Registry::contract Error::in_document Violation::at Violation::conflict
Violation::node Violation::node_issue Violation::route Violation::under
Violation::with_conflict Violation::with_route
""".split())

# Group by workflow. A path is kept on the original Rust owner even when
# an adapter uses a different representation for a borrowed argument.
GROUPS = {
    "Read and write": ("graaf", "Registry", "graaf_schemars", "graaf_schema", "graaf_format"),
    "Load a project schema": ("Schema", "GraphInstance"),
    "Inspect a registered graph type": ("SchemaInfo", "FieldSet", "Declaration", "EdgeVariant", "Segment", "Requirement", "Requirements"),
    "Query a checked graph": ("Checked", "Analyze", "GraphSchema", "Analysis", "Reachability", "Path"),
    "Edit a document": ("Document", "Edit", "Preview", "Syntax"),
    "Compare revisions": ("diff", "diff::Comparison", "diff::Policy"),
}
RECEIVERS = {
    "Schema": "schema", "GraphInstance": "instance",
    "Checked": "checked", "Analyze": "checked", "GraphSchema": "checked", "Analysis": "view",
    "Document": "doc", "Edit": "edit", "Preview": "preview", "Syntax": "syntax", "Path": "path",
    "SchemaInfo": "info", "FieldSet": "fields", "Declaration": "declaration", "EdgeVariant": "variant",
    "Reachability": "tree", "diff::Comparison": "comparison", "diff::Policy": "policy",
    "Requirement": "fact", "Segment": "segment",
}
# Use the public spelling for arguments that the transport moves into a value or receiver.
ARGS = {
    "Schema::from_str_at": ["document", "source"], "Schema::from_json_at": ["document", "source"],
    "Schema::parse_with_spans": ["document", "source"],
    "Schema::parse": ["document", "source"], "Schema::format": ["document", "source"],
    "Schema::to_string": [], "Schema::suggest_edges": [], "Schema::expected": ["prefix"],
    "graaf::schema_for": ["name"], "graaf_schemars::schema_for": ["name"],
    "graaf::expected": ["prefix"], "graaf_format::with_syntax": ["source"],
    "Checked::links_from": ["position"], "Path::edge_spans": ["doc"],
    "EdgeVariant::supports_dot": [], "EdgeVariant::accepts_source": ["source_kind"],
    "EdgeVariant::accepts_target": ["target_kind"], "EdgeVariant::check": ["source_kind", "target_kind"],
    "Declaration::is_reserved": ["key"], "FieldSet::resolve": ["field"],
    "Segment::push": ["path"], "Segment::ends": ["path"], "Reachability::verify": ["checked", "root"],
    "Document::edit": [], "Edit::apply": [], "Document::preview": ["target"], "Document::parse": ["document", "source"],
    "diff::compare": ["before", "after"], "diff::compare_by": ["before", "after", "identity"],
}
DOCS = {
    "Schema::definition": "Get an editable copy of the kinds, relations and rules.",
    "Schema::name": "Get the graph name expected before the opening brace.",
    "GraphInstance::checked": "Check a project file and query its connections by their original positions.",
    "Analysis::node": "Look up a node ID and return its zero-based position.",
    "Checked::links_from": "Given a node position, return target positions and arrow positions.",
    "Analysis::successors": "Given a node ID, return target IDs and arrow positions in declaration order.",
    "Analysis::predecessors": "Given a node ID, return source IDs and arrow positions in declaration order.",
    "Checked::new": "Check the supplied graph and return a checked snapshot.",
    "Checked::graph": "Get a copy you can edit without changing the checked graph.",
    "Document::into_parts": "Get the source, checked graph and locations together.",
    "Document::checked": "Get the graph checked against this revision’s text.",
    "Document::preview": "Preview a checked replacement. Inspect a full rewrite before saving.",
    "Document::edit": "Start a batch of edits to this revision.",
    "graaf::to_writer": "Check and format the whole graph before writing any text.",
    "graaf_format::with_syntax": "Read the checked graph, field ranges and syntax together.",
    "Syntax::key_for": "Locate the key of a value starting at this byte.",
    "diff::Comparison::changes": "Get the changes in report order.",
    "diff::Comparison::policies": "Get both decisions for every claim in the comparison.",
    "GraphSchema::outcomes": "List possible outcomes per arrow. An unknown result has no value.",
}

def inventory(api):
    methods = {op.rust: op for op in [*api.operations, *api.edits]}
    paths = methods.keys() | LOCAL | VALUES | HOST
    if len(paths) != sum(map(len, (api.operations, api.edits, LOCAL, VALUES, HOST))):
        raise ValueError("Classify each public Rust method exactly once")
    missing, stale = api.rust.keys() - paths, paths - api.rust.keys()
    if missing or stale:
        raise ValueError(f"Unmapped Rust methods {sorted(missing)}, missing in Rust {sorted(stale)}")
    owners = {name.rsplit("::", 1)[0] for name in methods.keys() | LOCAL}
    if unknown := owners.difference(*GROUPS.values()):
        raise ValueError(f"Missing package owners {sorted(unknown)}")
    return methods


def arguments(api, language, rust, op):
    if rust in ARGS:
        return ARGS[rust]
    if not op:
        return api.rust[rust]["params"]
    if op.owner == "Edit":
        return [edit_name(k, language) for k, _ in op.args]
    return [k for k, _ in op.required if k != "graph" or op.owner in ("graaf", "Checked") and op.method in ("to_string", "new")]


def receiver(language, owner, method):
    """Choose modules and constructors before applying language-specific casing."""
    rust = f"{owner}::{method}"
    if owner == "Schema" and method in ("load", "from_str_at", "from_json_at"):
        if language == "go":
            return "engine.Schema()", pascal(method).replace("Json", "JSON")
        if language == "ruby":
            return "Graaf::Schema", method
        return "graaf.Schema", camel(method) if language == "typescript" else method
    if rust == "Schema::to_string" and language == "ruby":
        return "schema", "to_s"
    if language == "go":
        if rust in ("Checked::new", "Document::parse", "Requirement::new", "Requirement::from_str", "Requirements::from_str"):
            return "engine", {
                "Checked::new": "NewChecked", "Document::parse": "ParseDocument",
                "Requirement::new": "NewRequirement", "Requirement::from_str": "RequirementFromStr",
                "Requirements::from_str": "RequirementsFromStr",
            }[rust]
        modules = {"graaf": "engine", "Registry": "engine", "graaf_format": "engine.Format()",
                   "graaf_schemars": "engine.Schemars()", "graaf_schema": "engine.Schema()",
                   "diff": "engine.Diff()"}
        if rust == "Segment::path":
            return "engine.Segment()", "Path"
        return modules.get(owner, RECEIVERS.get(owner)), pascal(method)

    if language == "ruby":
        modules = {"graaf": "Graaf", "Registry": "Graaf", "graaf_format": "Graaf::Format",
                   "graaf_schemars": "Graaf::Schemars", "graaf_schema": "Graaf::Schema", "diff": "Graaf::Diff"}
        prefix = "Graaf::"
    else:
        modules = {"graaf": "graaf", "Registry": "graaf", "graaf_format": "graaf.format",
                   "graaf_schemars": "graaf.schemars", "graaf_schema": "graaf.schema", "diff": "graaf.diff"}
        prefix = "graaf."
    if method in ("new", "parse", "from_str", "path") and owner in ("Checked", "Document", "Requirement", "Requirements", "Segment"):
        return prefix + owner, camel(method) if language == "typescript" else method
    return modules.get(owner, RECEIVERS.get(owner)), camel(method) if language == "typescript" else method

def call(api, language, rust, op):
    if rust == "GraphInstance::checked":
        return "schema.Analysis(ctx, document, source)" if language == "go" else "schema.analysis(document, source)"
    owner, method = rust.rsplit("::", 1)
    target, member = receiver(language, owner, method)
    if rust in ("Schema::definition", "Schema::name") and language != "go":
        return f"{target}.{member}"
    args = list(arguments(api, language, rust, op))
    optional = [k for k, _ in op.optional if k != "selection"] if op else []
    entry = (owner == "graaf" and method != "schema_for" or owner in ("graaf_format", "graaf_schema")
             or rust in ("Checked::new", "Document::parse"))
    if language == "go":
        if owner == "diff::Comparison":
            return f"{target}.{member}"
        args = ["sourceID" if k == "source_id" else camel(k) for k in [*args, *optional]]
        if rust in ("Segment::push", "Segment::ends"):
            args.insert(0, "engine")
        if entry or owner in ("Segment", "Requirements") or rust in ("Requirement::new", "Requirement::from_str"):
            args.append("opts")
        enters_rust = op and owner != "Edit" and rust != "Document::edit"
        if enters_rust or entry or rust in ("Schema::load", "Edit::apply", "Checked::outgoing") or owner == "Syntax":
            args.insert(0, "ctx")
        if rust == "Analysis::select":
            args = ["indices"]
    elif language == "typescript":
        args = [camel(k) for k in args]
        if entry or optional:
            args.append("options?")
        if rust == "graaf::from_file":
            args[0] = "file"
    elif language == "ruby":
        args.extend(f"{k}: nil" for k in optional)
    elif optional:
        args.extend(["*", *(f"{k}=None" for k in optional)])
    if not target:
        raise ValueError(f"No {language} receiver for {rust}")
    suffix = "" if not args and language == "ruby" else f"({', '.join(args)})"
    prefix = "await " if language == "typescript" and method in ("from_file", "to_writer", "load") else ""
    return f"{prefix}{target}.{member}{suffix}"


def tables(api, language):
    methods = inventory(api)
    for title, owners in GROUPS.items():
        yield f"\n### {title}\n"
        yield "| Rust | Package | What it does |"
        yield "| --- | --- | --- |"
        for owner in owners:
            for rust, signature in api.rust.items():
                if rust.rsplit("::", 1)[0] != owner or rust in HOST or rust in VALUES:
                    continue
                op = methods.get(rust)
                doc = signature["doc"]
                if op and op.owner != "Edit":
                    doc = op.doc
                doc = DOCS.get(rust, summary({"description": doc})).replace("Borrow ", "Return ")
                if rust == "Schema::from_json_at" and language != "go":
                    doc = "Check a JSON string or an edited definition and return a new schema."
                name = rust + ("!" if rust == "graaf::schema_for" else "")
                yield f"| `{name}` | `{call(api, language, rust, op)}` | {doc} |"
                if rust == "Schema::from_json_at" and language == "go":
                    yield "| `Schema::try_from` | `engine.Schema().FromDefinition(ctx, document, definition)` | Check an edited definition and return a new schema. |"
