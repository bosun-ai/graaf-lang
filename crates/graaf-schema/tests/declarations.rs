//! The schema crate must be useful to a tool that never opens a Graaf file.
use graaf_schema::{
    CompiledSchema, KindDefinition, NodeShape, RelationDefinition, RelationShape, SchemaDefinition,
    Vocabulary,
};

fn library() -> SchemaDefinition {
    let kinds = ["Author", "Book", "Publisher", "Edition"].map(|kind| KindDefinition {
        name: kind.into(),
        definition: NodeShape::Unit,
        positional: None,
    });
    let relations =
        [("Author", "Book"), ("Publisher", "Edition")].map(|(from, to)| RelationDefinition {
            from: from.into(),
            to: to.into(),
            definition: RelationShape::Edge("owns".into()),
            value: None,
            fields: graaf_schema::RecordFields::new(),
        });
    SchemaDefinition {
        name: "Library".into(),
        kinds: kinds.into(),
        relations: relations.into(),
        rules: graaf_schema::SchemaRules {
            acyclic: true,
            ..Default::default()
        },
    }
}

#[test]
fn the_schema_owns_exact_pairs_even_when_two_arrows_share_a_name() {
    let schema = CompiledSchema::try_from(library()).unwrap();
    assert_eq!(schema.name(), "Library");
    assert!(schema.definition().rules.acyclic);
    assert_eq!(schema.edge_names(None, None).count(), 1);
    let allowed = |from: &str, to: &str| schema.edge_names(Some(from), Some(to)).count();
    assert_eq!(allowed("Author", "Book"), 1);
    assert_eq!(allowed("Publisher", "Edition"), 1);
    assert_eq!(allowed("Author", "Edition"), 0);
    assert_eq!(allowed("Publisher", "Book"), 0);
}

#[test]
fn invalid_declarations_fail_before_any_graph_is_read() {
    let mut definition = library();
    definition.relations[1].from = "Writer".into();
    let issue = CompiledSchema::try_from(definition).unwrap_err();
    assert_eq!(issue.path, "relations[1].from");
    let mut definition = library();
    definition.kinds[1].name = "Author".into();
    let issue = CompiledSchema::try_from(definition).unwrap_err();
    assert_eq!(issue.path, "kinds[1].name");
    assert_eq!(issue.conflict(), Some("kinds[0].name"));
    let mut definition = library();
    definition.relations[1].value = Some(graaf_schema::Scalar::U8);
    let issue = CompiledSchema::try_from(definition).unwrap_err();
    assert_eq!(issue.path, "relations[1].definition.edge");
    assert_eq!(issue.conflict(), Some("relations[0].definition.edge"));
}

#[test]
fn text_fields_accept_strings_from_both_owned_and_borrowed_decoders() {
    use graaf_schema::Scalar;
    use serde::de::value::{BorrowedStrDeserializer, Error, StringDeserializer, U32Deserializer};

    let text = "the first line\n🚉";
    assert!(Scalar::String.accepts(BorrowedStrDeserializer::<Error>::new(text)));
    assert!(Scalar::String.accepts(StringDeserializer::<Error>::new(text.to_owned())));
    assert!(!Scalar::String.accepts(U32Deserializer::<Error>::new(42)));
}
