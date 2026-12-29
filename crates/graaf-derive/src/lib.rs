//! Derives for Graaf's typed graph contract. Serde owns field and variant names.
mod edge;
mod edge_options;
mod expansion;
mod field;
mod fields;
mod graph;
mod node;
mod roles;
mod vocabulary;

expansion::derive!(GraphSchema, graph_schema, graph::graph);
expansion::derive!(Node, derive_node, node::node);
expansion::derive!(Field, derive_field, field::field);
expansion::derive!(Fields, derive_fields, fields::fields);
expansion::derive!(Edge, derive_edge, edge::edge);
expansion::derive!(NodeKind, node_kind, vocabulary::kinds);
expansion::derive!(Ports, derive_ports, vocabulary::ports);
expansion::derive!(EdgeKind, edge_kind, vocabulary::edge_kinds);
