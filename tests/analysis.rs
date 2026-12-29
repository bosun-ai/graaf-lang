#![cfg(feature = "analysis")]
#[path = "../examples/codebase/schema.rs"]
mod schema;
use graaf::{Analyze, EdgeIndex, GraphSchema, NodeIndex};
use schema::{Codebase, Relation};
use std::fmt::Write;

const TEXT: &str = r#"Codebase {
    park: Symbol("park")
    canal: Symbol("canal")
    quay: Symbol("quay")
    lake: Symbol("lake")
    park -uses {kind:"call" site_count:1}-> canal
    quay -uses {kind:"call" site_count:1}-> park
    park -uses {kind:"type" site_count:1}-> canal
    canal -uses {kind:"call" site_count:1}-> quay
    park -uses {kind:"type" site_count:2}-> quay
}"#;

#[test]
fn connections_retain_source_positions_even_after_filtering() {
    let graph = graaf::from_str::<Codebase>(TEXT).unwrap();
    let a = graph.analysis();
    assert_eq!(graph.index_bytes(), 60);
    assert_eq!(graph.graph().entry(), None);
    let park = a.node("park").unwrap();
    let canal = a.node("canal").unwrap();
    let quay = a.node("quay").unwrap();
    let lake = a.node("lake").unwrap();
    assert_eq!(a.node("absent").unwrap_err().path, "nodes");
    assert_eq!(
        a.successors(park)
            .map(|link| link.edge.index())
            .collect::<Vec<_>>(),
        [0, 2, 4]
    );
    assert_eq!(
        a.predecessors(quay)
            .map(|link| (link.node, link.edge.index()))
            .collect::<Vec<_>>(),
        [(canal, 3), (park, 4)]
    );
    assert_eq!(a.reachable_from(park), [park, canal, quay]);
    assert!(!a.dominates(park, canal, quay));
    assert!(!a.dominates(park, park, lake));
    assert!(a.shortest_path(park, lake).is_none());
    assert_eq!(a.shortest_path(park, quay).unwrap().edges()[0].index(), 4);
    let calls = a.select(|e| {
        matches!(
            e.relation,
            Relation::Uses {
                kind: schema::UseKind::Call,
                ..
            }
        )
    });
    assert!(calls.dominates(park, canal, quay));
    assert!(calls.dominates(park, park, quay));
    assert!(calls.dominates(park, quay, quay));
    assert_eq!(
        calls.shortest_path(park, quay).unwrap().nodes(),
        [park, canal, quay]
    );
    assert_eq!(calls.predecessors(canal).count(), 1);
    assert_eq!(calls.shortest_path(park, park).unwrap().nodes(), [park]);
}

fn numbers(edges: &[EdgeIndex]) -> Vec<usize> {
    edges.iter().map(|e| e.index()).collect()
}

#[test]
fn cycles_and_components_include_isolated_vertices_and_parallel_links() {
    let graph = graaf::from_str::<Codebase>(TEXT).unwrap();
    let a = graph.analysis();
    let cycle = a.cycle().unwrap();
    assert_eq!(numbers(cycle.edges()), [0, 3, 1]);
    assert_eq!(a.topological_order().unwrap_err().witness(), &cycle);
    let mut groups = a
        .strongly_connected_components()
        .into_iter()
        .map(|group| {
            let mut v = group.into_iter().map(NodeIndex::index).collect::<Vec<_>>();
            v.sort_unstable();
            v
        })
        .collect::<Vec<_>>();
    groups.sort();
    assert_eq!(groups, [vec![0, 1, 2], vec![3]]);
    let dag = a.select(|e| e.from != "quay");
    let order = dag.topological_order().unwrap();
    let at = |id: &str| {
        order
            .iter()
            .position(|v| *v == dag.node(id).unwrap())
            .unwrap()
    };
    assert!(at("park") < at("canal") && at("canal") < at("quay"));
    assert_eq!(order.len(), 4);
    assert!(dag.cycle().is_none());
    assert_eq!(dag.strongly_connected_components().len(), 4);
    let empty = graaf::from_str::<Codebase>("Codebase {}").unwrap();
    assert_eq!(empty.analysis().topological_order().unwrap(), []);
}

#[test]
fn simple_paths_have_explicit_depth_and_count_limits_and_keep_parallel_edges() {
    let graph = graaf::from_str::<Codebase>(TEXT).unwrap();
    let view = graph.analysis();
    let park = view.node("park").unwrap();
    let quay = view.node("quay").unwrap();
    let paths = |depth, limit| {
        view.simple_paths(park, quay, depth, limit)
            .map(|p| numbers(p.edges()))
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(4, 4), [vec![0, 3], vec![2, 3], vec![4]]);
    assert_eq!(paths(1, 2), [vec![4]]);
    assert_eq!(paths(2, 1), [vec![0, 3]]);
    assert_eq!(paths(2, 0), Vec::<Vec<usize>>::new());
    assert_eq!(paths(0, 2), Vec::<Vec<usize>>::new());
    assert_eq!(
        view.simple_paths(park, park, 0, 1).next().unwrap().nodes(),
        [park]
    );
}

#[test]
fn deep_chains_and_self_loops_need_no_recursion() {
    let mut text = String::from("Codebase { ");
    for i in 0..20000 {
        writeln!(text, "n{i}: Symbol(\"stop\")").unwrap();
        if i != 0 {
            writeln!(
                text,
                "n{} -uses {{kind:\"call\" site_count:1}}-> n{i}",
                i - 1
            )
            .unwrap();
        }
    }
    text.push_str("n19999 -uses {kind:\"call\" site_count:1}-> n19999 }");
    let graph = graaf::from_str::<Codebase>(&text).unwrap();
    let view = graph.analysis();
    assert_eq!(view.strongly_connected_components().len(), 20000);
    assert_eq!(numbers(view.cycle().unwrap().edges()), [19999]);
    assert_eq!(
        view.simple_paths(
            view.node("n0").unwrap(),
            view.node("n19999").unwrap(),
            20000,
            1
        )
        .next()
        .unwrap()
        .nodes()
        .len(),
        20000
    );
}

#[test]
fn three_vertex_graphs_agree_with_the_lean_path_model() {
    let oracle = include_str!("../proofs/analysis.txt");
    assert_eq!(oracle.lines().count(), 512);
    for (mask, answers) in oracle.lines().enumerate() {
        let mut source =
            String::from("Codebase { v0: Symbol(\"x\") v1: Symbol(\"y\") v2: Symbol(\"z\") ");
        for i in 0..9 {
            if mask & (1 << i) != 0 {
                writeln!(
                    source,
                    "v{} -uses {{kind:\"call\" site_count:1}}-> v{}",
                    i / 3,
                    i % 3
                )
                .unwrap();
            }
        }
        source.push('}');
        let graph = graaf::from_str::<Codebase>(&source).unwrap();
        let a = graph.analysis();
        let components = a.strongly_connected_components();
        let mut verdicts = String::new();
        for start in graph.node_indices() {
            for end in graph.node_indices() {
                let shortest = a.shortest_path(start, end);
                let paths = a.simple_paths(start, end, 3, 10).count();
                assert_eq!(a.reachable_from(start).contains(&end), shortest.is_some());
                let component = components
                    .iter()
                    .any(|g| g.contains(&start) && g.contains(&end));
                let dist = shortest.as_ref().map_or(9, |p| p.edges().len());
                let mut gates = 0;
                for mark in graph.node_indices() {
                    if a.dominates(start, mark, end) {
                        gates += 1 << mark.index();
                    }
                }
                write!(verdicts, "{dist}{paths}{}{gates}", u8::from(component)).unwrap();
            }
        }
        let cycle = a.cycle();
        if let Some(path) = &cycle {
            assert_eq!(path.nodes().first(), path.nodes().last());
            assert_ne!(path.edges(), []);
            for (pair, id) in path.nodes().windows(2).zip(path.edges()) {
                assert!(
                    graph
                        .links_from(pair[0])
                        .iter()
                        .any(|link| link.edge == *id && link.node == pair[1])
                );
            }
        }
        let back = a.back_edges(a.node("v0").unwrap());
        assert_eq!(!back.is_empty(), cycle.is_some());
        write!(verdicts, "{}", u8::from(cycle.is_some())).unwrap();
        assert_eq!(verdicts, answers, "mask {mask}");
    }
}
