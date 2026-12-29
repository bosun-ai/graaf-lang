#[path = "../examples/fields/schema.rs"]
mod schema;
use graaf::{Field, Fields, GraphSchema};
use schema::{Calibration, Limit, Stage, Unit, Wire};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

type Settings<T> = BTreeMap<String, T>;

#[derive(Debug, Deserialize, Serialize, PartialEq, GraphSchema, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Camera {
    #[serde(rename = "settings", alias = "controls")]
    options: Settings<Setting>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    notes: BTreeMap<String, serde_json::Value>,
    #[serde(flatten)]
    device: Device,
    #[graaf(nodes)]
    nodes: Vec<Stage>,
    #[graaf(edges)]
    edges: Vec<Wire>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, JsonSchema, Fields)]
struct Device {
    limits: std::collections::HashMap<String, Limit>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Field, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Setting {
    #[graaf(ty)]
    data_type: Unit,
    #[graaf(required)]
    #[serde(rename = "must")]
    mandatory: bool,
    #[graaf(default)]
    #[serde(
        rename = "initial.value",
        alias = "initial",
        skip_serializing_if = "Option::is_none"
    )]
    fallback: Option<u16>,
    // These are normal metadata in this schema.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    required: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<String>,
}

const SOURCE: &str = r#"Camera {
    settings {
        width: Pixels
        height: Pixels?
        "focus.x": Pixels = 64 with { type: "slider" required: "lens" default: "center" }
    }
    limits { burst: Frames = 5 }
    start: Capture
}"#;

#[test]
fn each_group_uses_its_own_serialized_fields_in_both_directions() {
    let checked = graaf::from_str::<Camera>(SOURCE).unwrap();
    let camera = checked.graph();
    assert!(camera.options["width"].mandatory);
    assert!(!camera.options["height"].mandatory);
    let data = serde_json::to_value(camera).unwrap();
    assert_eq!(
        data["settings"]["focus.x"],
        json!({
            "dataType": "Pixels", "must": false, "initial.value": 64,
            "type": "slider", "required": "lens", "default": "center"
        })
    );
    assert_eq!(
        data["limits"]["burst"],
        json!({"unit": "Frames", "enforced": false, "ceiling": 5})
    );
    let printed = graaf::to_string(camera).unwrap();
    for line in [
        "width: Pixels",
        "height: Pixels?",
        r#""focus.x": Pixels = 64 with"#,
        "burst: Frames = 5",
    ] {
        assert!(printed.contains(line), "{printed}");
    }
    let mut bytes = vec![];
    graaf::to_writer(&mut bytes, camera).unwrap();
    assert_eq!(bytes, printed.as_bytes());
    assert_eq!(graaf::from_str::<Camera>(&printed).unwrap().graph(), camera);
    assert_eq!(
        graaf::expected::<Camera>("Camera { settings { width: Pix"),
        Some(graaf::Expected::FieldType("settings"))
    );
}

#[test]
fn schema_consumers_can_discover_field_roles_without_reading_the_rust_type() {
    let schema = graaf_schemars::schema_for::<Camera>();
    let extension = &schema.as_value()["x-graaf"];
    assert!(extension.get("parameters").is_none());
    assert_eq!(
        extension["fields"],
        json!({
            "settings": {"type": "dataType", "required": "must", "default": "initial.value"},
            "limits": {"type": "unit", "required": "enforced", "default": "ceiling"}
        })
    );
    assert_eq!(
        extension["fields"],
        json!(graaf::schema_for!(Camera))["fields"]
    );
}

#[test]
fn bad_declarations_point_into_the_declared_fields_of_the_right_map() {
    let (_, spans) = graaf::from_str_with_spans::<Camera>(SOURCE).unwrap();
    assert_eq!(
        &SOURCE[spans[r#"settings["focus.x"]["initial.value"]"#].clone()],
        "64"
    );
    assert_eq!(&SOURCE[spans["settings.width.dataType"].clone()], "Pixels");
    assert_eq!(&SOURCE[spans["limits.burst.ceiling"].clone()], "5");
    assert_eq!(&SOURCE[spans["settings.height.must"].clone()], "?");
    assert_eq!(&SOURCE[spans["limits.burst.enforced"].clone()], "=");
    assert_eq!(&SOURCE[spans["settings.width.must"].clone()], "Pixels");
    for (old, new, path, token) in [
        (
            "width: Pixels",
            "width: Pix",
            "settings.width.dataType",
            "Pix",
        ),
        (
            "= 64",
            "= -3",
            r#"settings["focus.x"]["initial.value"]"#,
            "-3",
        ),
        ("= 5", "= false", "limits.burst.ceiling", "false"),
        (
            "burst: Frames = 5",
            "burst: Bad",
            "limits.burst.unit",
            "Bad",
        ),
        (
            "burst: Frames",
            "burst: Invalid",
            "limits.burst.unit",
            "Invalid",
        ),
        (
            "height: Pixels?",
            "height: Pixels? with { must: true }",
            "settings.height.must",
            "must",
        ),
        (
            "height: Pixels?",
            "height: Pixels with { dataType: 1 }",
            "settings.height.dataType",
            "dataType",
        ),
        (
            "height: Pixels?",
            r#"height: Pixels? with { "initial.value": 2 }"#,
            r#"settings.height["initial.value"]"#,
            r#""initial.value""#,
        ),
        (
            "height: Pixels?",
            "height: Pixels? with { initial: 2 }",
            "settings.height.initial",
            "initial",
        ),
        (
            "burst: Frames = 5",
            "burst: Frames with { ceiling: 4 }",
            "limits.burst.ceiling",
            "ceiling",
        ),
    ] {
        let source = SOURCE.replace(old, new);
        let error = graaf::from_str_at::<Camera>("camera.graaf", &source).unwrap_err();
        assert_eq!(error.document(), std::path::Path::new("camera.graaf"));
        assert_eq!(error.path(), path, "{error}");
        assert_eq!(&source[error.span()], token, "{error}");
        let mapped = graaf::from_str_with_spans::<Camera>(&source).unwrap_err();
        assert_eq!((mapped.path(), mapped.span()), (path, error.span()));
    }
}

#[test]
fn an_ordinary_field_with_identical_data_never_opts_in_by_shape() {
    let source = SOURCE.replace(
        "start: Capture",
        r#"notes: { raw: { dataType: "Pixels", must: true } }
    start: Capture"#,
    );
    let checked = graaf::from_str::<Camera>(&source).unwrap();
    let printed = graaf::to_string(checked.graph()).unwrap();
    assert!(printed.contains("notes: {"), "{printed}");
    assert_eq!(
        graaf::from_str::<Camera>(&printed).unwrap().graph(),
        checked.graph()
    );
    let wrong = SOURCE.replace("settings {", "notes {");
    let error = graaf::from_str::<Camera>(&wrong).unwrap_err();
    assert_eq!(error.path(), "notes");
    assert_eq!(&wrong[error.span()], "notes");
}

#[test]
fn forms_that_have_no_shorthand_stay_lossless_per_group() {
    let source = SOURCE.replace(
        "limits { burst: Frames = 5 }",
        r#"limits: { burst: { unit: "Frames", enforced: true, ceiling: 5 } }"#,
    );
    let checked = graaf::from_str::<Camera>(&source).unwrap();
    let printed = graaf::to_string(checked.graph()).unwrap();
    assert!(printed.contains("limits: {"));
    assert!(printed.contains("settings {"));
    assert_eq!(
        graaf::from_str::<Camera>(&printed).unwrap().graph(),
        checked.graph()
    );
}

#[cfg(feature = "edit")]
#[test]
fn editing_a_default_uses_the_mapped_path_and_preserves_surrounding_source() {
    use graaf::Segment::{Field, Key};
    let text = SOURCE.replace("= 64", "= // manual focus\n             64");
    let doc = graaf::Document::<Camera>::parse("camera.graaf", &text).unwrap();
    let mut edit = doc.edit();
    edit.set(
        &[Field("settings"), Key("focus.x"), Field("initial.value")],
        &88,
    )
    .unwrap();
    assert_eq!(edit.apply().unwrap().source(), text.replace("64", "88"));
}

#[test]
fn an_incomplete_default_is_located_at_the_operator_in_its_own_declaration() {
    for declaration in ["height: Pixels =", "height: Pixels? = 0"] {
        let source = SOURCE.replace("height: Pixels?", declaration);
        let error = graaf::from_str::<Camera>(&source).unwrap_err();
        assert_eq!(error.path(), r#"settings.height["initial.value"]"#);
        assert_eq!(&source[error.span()], "=");
    }
}

#[test]
fn the_example_uses_plain_rust_fields_and_its_own_type_vocabulary() {
    let source = include_str!("../examples/fields/calibration.graaf");
    let checked = graaf::from_str::<Calibration>(source).unwrap();
    let printed = graaf::to_string(checked.graph()).unwrap();
    assert!(printed.contains("burst: Frames = 5"));
    assert_eq!(
        graaf::from_str::<Calibration>(&printed).unwrap().graph(),
        checked.graph()
    );
}

#[test]
fn a_map_can_use_a_serde_alias_when_reading_and_its_own_name_when_writing() {
    let source = SOURCE.replace("settings {", "controls {");
    let checked = graaf::from_str::<Camera>(&source).unwrap();
    let printed = graaf::to_string(checked.graph()).unwrap();
    assert!(printed.contains("settings {"));
    assert!(!printed.contains("controls"));
    assert_eq!(
        graaf::expected::<Camera>("Camera { controls { width: Pix"),
        Some(graaf::Expected::FieldType("settings"))
    );
    let schema = json!(graaf::schema_for!(Camera));
    assert!(schema["fields"].get("controls").is_none());
}

#[test]
fn a_map_can_read_one_name_and_use_another_for_paths_and_output() {
    #[derive(Debug, Deserialize, Serialize, GraphSchema, PartialEq)]
    struct Probe {
        #[serde(rename(serialize = "settings", deserialize = "controls"), default)]
        options: Settings<Setting>,
        #[graaf(nodes)]
        nodes: Vec<Stage>,
        #[graaf(edges)]
        edges: Vec<Wire>,
    }

    for source in [
        "Probe { controls { width: Pixels } start: Capture }",
        r#"Probe { controls: { width: { dataType: "Pixels", must: true } } start: Capture }"#,
    ] {
        let (checked, spans) = graaf::from_str_with_spans::<Probe>(source).unwrap();
        assert!(checked.graph().options["width"].mandatory);
        assert!(spans.contains_key("settings.width.must"));
        let printed = graaf::to_string(checked.graph()).unwrap();
        assert!(printed.contains("settings {"));
        assert_eq!(
            graaf::from_str::<Probe>(&printed).unwrap().graph(),
            checked.graph()
        );

        let duplicate = source.replace("start:", "settings {} start:");
        let error = graaf::from_str::<Probe>(&duplicate).unwrap_err();
        assert_eq!(error.path(), "settings");
        assert_eq!(&duplicate[error.span()], "settings");

        let invalid = source.replace("Pixels", "Unknown");
        let error = graaf::from_str::<Probe>(&invalid).unwrap_err();
        assert_eq!(error.path(), "settings.width.dataType");
        assert_eq!(invalid[error.span()].trim_matches('"'), "Unknown");

        #[cfg(feature = "edit")]
        {
            use graaf::Segment::{Field, Key};
            let doc = graaf::Document::<Probe>::parse("probe.graaf", source).unwrap();
            let mut edit = doc.edit();
            edit.set(&[Field("settings"), Key("width"), Field("must")], &false)
                .unwrap();
            let next = edit.apply().unwrap();
            assert!(!next.checked().graph().options["width"].mandatory);
            assert!(next.source().contains("controls"));
        }
    }
}

#[test]
fn a_generic_value_can_declare_its_field_contract() {
    #[derive(Debug, Deserialize, GraphSchema)]
    struct Generic<T: Field> {
        limits: BTreeMap<String, T>,
        #[graaf(nodes)]
        nodes: Vec<Stage>,
        #[graaf(edges)]
        edges: Vec<Wire>,
    }
    let source = "Generic { limits { burst: Frames = 5 } start: Capture }";
    let checked = graaf::from_str::<Generic<Limit>>(source).unwrap();
    assert_eq!(checked.graph().limits.len(), 1);
}

#[cfg(feature = "edit")]
#[test]
fn changing_types_and_optional_flags_only_edits_their_tokens() {
    use graaf::Segment::{Field, Key};
    let text = SOURCE.replace("width: Pixels", "width: Pixels // sensor");
    let doc = graaf::Document::<Camera>::parse("camera.graaf", &text).unwrap();
    let mut edit = doc.edit();
    edit.set(
        &[Field("settings"), Key("width"), Field("dataType")],
        &Unit::Frames,
    )
    .unwrap();
    edit.set(&[Field("settings"), Key("width"), Field("must")], &false)
        .unwrap();
    edit.set(&[Field("settings"), Key("height"), Field("must")], &true)
        .unwrap();
    let expected = text
        .replace("width: Pixels", "width: Frames?")
        .replace("height: Pixels?", "height: Pixels");
    let next = edit.apply().unwrap();
    assert_eq!(next.source(), expected);
    let preview = doc.preview(next.checked().graph()).unwrap();
    assert!(!preview.is_rewrite());
    assert_eq!(preview.source(), expected);
    let mut edit = doc.edit();
    let required = [Field("limits"), Key("burst"), Field("enforced")];
    edit.set(&required, &false).unwrap();
    assert_eq!(edit.apply().unwrap().source(), text);
    let error = doc.edit().set(&required, &true).unwrap_err();
    assert!(
        matches!(error, graaf::EditError::Conflict { path, document, .. } if path == "limits.burst.enforced" && document == std::path::Path::new("camera.graaf"))
    );
}

#[cfg(feature = "edit")]
#[test]
fn replacing_a_compact_map_keeps_the_rest_of_the_document_intact() {
    use graaf::Segment::Field;
    let text = SOURCE.replace("limits {", "limits // fps\n    {");
    let doc = graaf::Document::<Camera>::parse("camera.graaf", &text).unwrap();
    for replacement in [
        "limits { burst: Frames = 12 duration: Frames? }",
        r#"limits: { width: { unit: "Pixels", enforced: true, ceiling: 4 } }"#,
        "limits {}",
    ] {
        let target = SOURCE.replace("limits { burst: Frames = 5 }", replacement);
        let camera = graaf::from_str::<Camera>(&target).unwrap();
        let mut edit = doc.edit();
        edit.set(&[Field("limits")], &camera.graph().device.limits)
            .unwrap();
        let next = edit.apply().unwrap();
        assert_eq!(next.checked().graph(), camera.graph());
        assert!(
            next.source()
                .starts_with(text.split_once("limits").unwrap().0)
        );
        assert!(next.source().contains("// fps\n"));
        assert!(next.source().ends_with("\n    start: Capture\n}"));
    }
}

#[cfg(feature = "edit")]
#[test]
fn setting_the_same_short_group_twice_has_the_same_effect_as_setting_it_once() {
    use graaf::Segment::Field;
    let text = SOURCE.replace("limits { burst: Frames = 5 }", "limits // fps\n    {}");
    let doc = graaf::Document::<Camera>::parse("camera.graaf", &text).unwrap();
    let mut edit = doc.edit();
    for _ in 0..2 {
        edit.set(&[Field("limits")], &doc.checked().graph().device.limits)
            .unwrap();
    }
    let next = edit.apply().unwrap();
    assert_eq!(next.source(), text.replace("limits //", "limits: //"));
    assert_eq!(next.checked().graph(), doc.checked().graph());
}

#[cfg(feature = "edit")]
#[test]
fn editing_an_aliased_map_uses_serde_paths_and_keeps_the_authored_name() {
    use graaf::Segment::{Field, Key};
    let source = SOURCE.replace("settings {", "controls { // lens");
    let doc = graaf::Document::<Camera>::parse("camera.graaf", &source).unwrap();
    let mut edit = doc.edit();
    edit.set(&[Field("settings"), Key("width"), Field("must")], &false)
        .unwrap();
    let next = edit.apply().unwrap();
    assert_eq!(
        next.source(),
        source.replace("width: Pixels", "width: Pixels?")
    );
    let preview = doc.preview(next.checked().graph()).unwrap();
    assert!(!preview.is_rewrite());
    assert_eq!(preview.source(), next.source());
    let mut group = doc.edit();
    group
        .set(&[Field("settings")], &next.checked().graph().options)
        .unwrap();
    let replaced = group.apply().unwrap();
    assert_eq!(replaced.checked().graph(), next.checked().graph());
    assert!(replaced.source().contains("controls:"));

    let mut repeated = replaced.edit();
    repeated
        .set(&[Field("settings"), Key("width"), Field("must")], &true)
        .unwrap();
    assert_eq!(
        repeated.apply().unwrap().checked().graph(),
        doc.checked().graph()
    );
}

#[test]
fn a_rejected_group_points_at_its_authored_name() {
    #[derive(Debug, Deserialize, GraphSchema)]
    struct Sensor {
        #[serde(rename = "settings", alias = "controls", deserialize_with = "nonempty")]
        _settings: Settings<Setting>,
        #[graaf(nodes)]
        nodes: Vec<Stage>,
        #[graaf(edges)]
        edges: Vec<Wire>,
    }

    fn nonempty<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Settings<Setting>, D::Error> {
        let settings = Settings::deserialize(input)?;
        if settings.is_empty() {
            return Err(serde::de::Error::custom("expected a setting"));
        }
        Ok(settings)
    }

    for source in ["Sensor { controls {} }", "Sensor { controls: {} }"] {
        let error = graaf::from_str::<Sensor>(source).unwrap_err();
        assert_eq!(error.path(), "settings");
        assert_eq!(&source[error.span()], "controls");
    }
}

#[test]
fn errors_in_an_aliased_group_name_the_serde_field_and_point_to_the_source_token() {
    let source = SOURCE
        .replace("settings {", "controls {")
        .replace("width: Pixels", "width: Bad");
    let error = graaf::from_str_at::<Camera>("camera.graaf", &source).unwrap_err();
    assert_eq!(error.path(), "settings.width.dataType");
    assert_eq!(&source[error.span()], "Bad");
}

#[cfg(feature = "edit")]
#[test]
fn changing_an_explicit_flag_keeps_the_ordinary_record_spelling() {
    use graaf::Segment::{Field, Key};
    let source = SOURCE.replace(
        "limits { burst: Frames = 5 }",
        r#"limits: { burst: { unit: "Frames", enforced: true, ceiling: 5 } }"#,
    );
    let doc = graaf::Document::<Camera>::parse("camera.graaf", &source).unwrap();
    let mut edit = doc.edit();
    edit.set(&[Field("limits"), Key("burst"), Field("enforced")], &false)
        .unwrap();
    edit.set(
        &[Field("limits"), Key("burst"), Field("unit")],
        &Unit::Pixels,
    )
    .unwrap();
    let next = edit.apply().unwrap();
    assert_eq!(
        next.source(),
        source
            .replace("\"Frames\"", "\"Pixels\"")
            .replace("enforced: true", "enforced: false")
    );
}
