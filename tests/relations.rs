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
