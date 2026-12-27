use graaf::{Edge, GraphSchema, Node, NodeKind};
use serde::{Deserialize, Serialize};

#[derive(GraphSchema, Debug, Deserialize, Serialize, PartialEq)]
#[graaf(require(reachable))]
#[serde(deny_unknown_fields)]
struct Network<'a> {
    #[graaf(entry)]
    start: &'a str,
    #[graaf(nodes)]
    #[serde(borrow)]
    stops: Vec<Stop<'a>>,
    #[graaf(edges)]
    #[serde(borrow)]
    lines: Vec<Line<'a>>,
}

#[derive(Node, Debug, Deserialize, Serialize, PartialEq)]
struct Stop<'a> {
    #[graaf(id)]
    #[serde(borrow)]
    name: StopId<'a>,
    #[graaf(kind)]
    kind: Kind,
    caption: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
struct StopId<'a>(&'a str);

impl AsRef<str> for StopId<'_> {
    fn as_ref(&self) -> &str {
        self.0
    }
}

#[derive(NodeKind, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
enum Kind {
    Station,
    Terminal { gates: u8 },
}

#[derive(graaf::Ports, Debug, Deserialize, Serialize, PartialEq)]
enum Service {
    Express,
    Local,
}

#[derive(Edge, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Line<'a> {
    #[graaf(from)]
    from: &'a str,
    #[graaf(to)]
    to: &'a str,
    #[graaf(ports)]
    service: Option<Service>,
    minutes: u16,
}

const ROUTE: &str = r#"Network {
    entry: central
    central: Station with { caption: "Central\nStation" }
    airport: Terminal { gates: 4 }
    central.express -> airport { minutes: 13 }
}"#;

#[test]
fn graph_identifiers_point_into_the_document_while_payloads_decode_normally() {
    let source = ROUTE.to_owned();
    let checked = graaf::from_str::<Network>(&source).unwrap();
    let network = checked.graph();
    let (to, line) = checked.outgoing(0).next().unwrap();
    assert_eq!(line.minutes, 13);
    assert_eq!(line.service, Some(Service::Express));
    assert_eq!(network.stops[to].name.0, "airport");
    assert_eq!(
        network.stops[0].caption.as_deref(),
        Some("Central\nStation")
    );
    let bytes = source.as_bytes().as_ptr_range();
    for id in [
        network.start,
        network.stops[0].name.0,
        network.stops[1].name.0,
        line.from,
        line.to,
    ] {
        assert!(bytes.contains(&id.as_ptr()));
    }
    let text = graaf::to_string(network).unwrap();
    let mut stream = Vec::new();
    graaf::to_writer(&mut stream, network).unwrap();
    assert_eq!(stream, text.as_bytes());
    let (again, spans) = graaf::from_str_with_spans::<Network>(&text).unwrap();
    assert_eq!(again.graph(), network);
    assert_eq!(&text[spans["lines[0].to"].clone()], "airport");
    assert!(
        text.as_bytes()
            .as_ptr_range()
            .contains(&again.graph().lines[0].to.as_ptr())
    );
}

#[test]
fn errors_in_borrowing_graphs_still_identify_the_invalid_reference_or_payload() {
    for (before, after) in [
        ("-> airport", "-> missing"),
        ("gates: 4", "gates: 999"),
        ("minutes: 13", "minutes: -1"),
    ] {
        let source = ROUTE.replace(before, after);
        let error = graaf::from_str::<Network>(&source).unwrap_err();
        assert_eq!(
            &source[error.span()],
            after.split_whitespace().last().unwrap(),
            "{error}"
        );
    }
}

#[test]
fn data_errors_select_the_offending_record_key_or_value() {
    for (before, after, path, token) in [
        (
            "Terminal { gates: 4 }",
            "Terminal // 🚉\r\n    {}",
            "stops[1].kind.Terminal",
            "Terminal",
        ),
        (
            "gates: 4",
            "gats:\n        4",
            "stops[1].kind.Terminal.gats",
            "gats",
        ),
        (
            "gates: 4",
            "gates:\n        999",
            "stops[1].kind.Terminal.gates",
            "999",
        ),
        ("minutes: 13", "mins:\n        13", "lines[0].mins", "mins"),
        (
            "entry: central",
            "entry: central\n    extra:\n        false",
            "extra",
            "extra",
        ),
        ("entry: central", "", "$", "Network"),
    ] {
        let source = format!("// city\n{}", ROUTE.replace(before, after));
        let plain = graaf::from_str_at::<Network>("map.graaf", &source).unwrap_err();
        let mapped = graaf::from_str_with_spans::<Network>(&source).unwrap_err();
        assert_eq!(plain.document(), std::path::Path::new("map.graaf"));
        for error in [plain, mapped] {
            assert_eq!(error.path(), path, "{error:?}");
            assert_eq!(&source[error.span()], token, "{error:?}");
        }
    }
}
