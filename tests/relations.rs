use graaf::{Edge, GraphSchema, Node, NodeKind};
use serde::{Deserialize, Serialize};

#[derive(GraphSchema, Debug, Serialize, Deserialize, PartialEq)]
struct City {
    #[graaf(nodes)]
    stations: Vec<Station>,
    #[graaf(edges)]
    routes: Vec<Route>,
}

#[derive(Node, Debug, Serialize, Deserialize, PartialEq)]
struct Station {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    category: Category,
}

#[derive(NodeKind, Debug, Serialize, Deserialize, PartialEq)]
enum Category {
    Metro,
    Hub { lines: u8 },
}

#[derive(Edge, Debug, Serialize, Deserialize, PartialEq)]
struct Route {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
    minutes: u16,
}

const CITY: &str = r"City {
    museum: Metro
    harbor: Hub { lines: 4 }
    airport: Metro
    museum -> harbor { minutes: 6 }
    harbor -> museum { minutes: 4 }
    museum -> harbor { minutes: 12 }
    museum -> museum { minutes: 3 }
}";

#[test]
fn cycles_parallel_routes_and_isolated_stations_are_ordinary_data() {
    let city = graaf::from_str::<City>(CITY).unwrap();
    let trips: Vec<_> = city.outgoing(0).map(|(i, r)| (i, r.minutes)).collect();
    assert_eq!(trips, [(1, 6), (1, 12), (0, 3)]);
    assert_eq!(city.outgoing(2).len(), 0);
    let text = graaf::to_string(city.graph()).unwrap();
    let copy = graaf::from_str::<City>(&text).unwrap();
    assert_eq!(copy.graph(), city.graph());
}

#[test]
#[cfg(feature = "petgraph")]
fn petgraph_can_traverse_a_city_without_losing_parallel_edges_or_copying_payloads() {
    let city = graaf::from_str::<City>(CITY).unwrap();
    let g = city.to_petgraph();
    assert_eq!(g.node_count(), 3);
    assert_eq!(g.edge_count(), 4);
    let source = g.node_indices().next().unwrap();
    assert!(std::ptr::eq(
        g[source],
        std::ptr::from_ref(&city.graph().stations[0])
    ));
    let mut minutes: Vec<_> = g.edges(source).map(|e| e.weight().minutes).collect();
    minutes.sort_unstable();
    assert_eq!(minutes, [3, 6, 12]);
}

#[test]
fn graph_checks_use_the_typed_document_even_for_programmatic_builders() {
    let mut data = graaf::from_str::<City>(CITY).unwrap().into_inner();
    data.stations.remove(1);
    let err = graaf::Checked::new(data).unwrap_err();
    assert_eq!(err.path, "routes[0].to");
}

#[test]
fn wrong_route_data_points_to_the_field_not_the_whole_graph() {
    let invalid = CITY.replace("minutes: 6", "minutes: 73000");
    let err = graaf::from_str::<City>(&invalid).unwrap_err();
    assert_eq!(&invalid[err.span()], "73000");
}

#[derive(GraphSchema, Debug, Deserialize)]
#[graaf(check_edge = route)]
struct Shuttle {
    #[graaf(nodes)]
    stations: Vec<Station>,
    #[graaf(edges)]
    routes: Vec<Route>,
}

fn route(from: &Station, edge: &Route, to: &Station) -> Result<(), graaf::Violation> {
    match (&from.category, &to.category) {
        (Category::Metro, Category::Hub { .. }) if edge.minutes > 0 => Ok(()),
        (Category::Metro, Category::Hub { .. }) => Err(graaf::Violation::at(
            "minutes",
            "shuttles need positive time",
        )),
        _ => Err(graaf::Violation::at(
            "$",
            "shuttles must link a metro stop to a hub",
        )),
    }
}

#[test]
fn the_host_can_require_specific_endpoint_types_and_edge_data() {
    let source = "Shuttle { a: Metro b: Hub { lines: 2 } a -> b { minutes: 3 } }";
    let checked = graaf::from_str::<Shuttle>(source).unwrap();
    let mut city = checked.into_inner();
    city.routes[0].minutes = 0;
    let invalid = graaf::Checked::new(city).unwrap_err();
    assert_eq!(invalid.path, "routes[0].minutes");
    let zero = source.replace("minutes: 3", "minutes: 0");
    let error = graaf::from_str::<Shuttle>(&zero).unwrap_err();
    assert_eq!(&zero[error.span()], "0");
    let wrong = source.replace("a -> b", "b -> a");
    let err = graaf::from_str::<Shuttle>(&wrong).unwrap_err();
    assert!(err.to_string().contains("metro stop to a hub"));
    assert_eq!(wrong[err.span()].trim(), "b -> a { minutes: 3 }");
    assert_eq!(graaf::schema_for!(Shuttle).rules.edge_rule, Some("route"));
}
