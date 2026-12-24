use graaf::{Checked, Edge, GraphSchema, Node, NodeKind, Reachability};
use serde::Deserialize;

#[derive(Debug, Deserialize, GraphSchema)]
struct Network {
    #[graaf(nodes)]
    nodes: Vec<Vertex>,
    #[graaf(edges)]
    edges: Vec<Link>,
}

#[derive(Debug, Deserialize, GraphSchema)]
#[graaf(require(acyclic))]
struct Dag {
    #[graaf(nodes)]
    nodes: Vec<Vertex>,
    #[graaf(edges)]
    edges: Vec<Link>,
}

#[derive(Debug, Deserialize, Node)]
struct Vertex {
    #[graaf(id)]
    id: String,
    #[graaf(kind)]
    kind: Class,
}

#[derive(Debug, Deserialize, NodeKind)]
enum Class {
    City,
}

#[derive(Debug, Deserialize, Edge)]
struct Link {
    #[graaf(from)]
    from: String,
    #[graaf(to)]
    to: String,
}

fn network(size: usize, bits: usize) -> Network {
    let nodes = (0..size)
        .map(|id| Vertex {
            id: format!("n{id}"),
            kind: Class::City,
        })
        .collect();
    let edges = (0..size * size)
        .filter(|i| bits & (1 << i) != 0)
        .map(|i| Link {
            from: format!("n{}", i / size),
            to: format!("n{}", i % size),
        })
        .collect();
    Network { nodes, edges }
}

#[test]
fn certificates_and_cycle_checks_agree_with_transitive_closure_on_every_small_graph() {
    let mut cases = 0;
    for n in 1..=3 {
        for mask in 0..1 << (n * n) {
            // Independent Warshall oracle. A diagonal entry needs a real cycle.
            let mut paths = [[false; 3]; 3];
            for index in 0..n * n {
                paths[index / n][index % n] = mask & (1 << index) != 0;
            }
            for k in 0..n {
                for i in 0..n {
                    for j in 0..n {
                        paths[i][j] |= paths[i][k] && paths[k][j];
                    }
                }
            }
            let checked = Checked::new(network(n, mask)).unwrap();
            assert!(matches!(checked.graph().nodes[0].kind, Class::City));
            for (root, reachable) in paths.iter().enumerate().take(n) {
                let proof = checked.reachability_from(root);
                let all = (0..n).all(|j| root == j || reachable[j]);
                assert_eq!(proof.is_ok(), all, "n={n} mask={mask} root={root}");
                if let Ok(proof) = proof {
                    assert!(proof.verify(checked.graph(), root));
                    assert_eq!(proof.tree_edges.len(), n - 1);
                    for i in 0..proof.tree_edges.len() {
                        let mut corrupt = proof.clone();
                        corrupt.tree_edges[i] = u32::MAX;
                        assert!(!corrupt.verify(checked.graph(), root));
                        corrupt.tree_edges.remove(i);
                        assert!(!corrupt.verify(checked.graph(), root));
                    }
                }
                cases += 1;
            }
            let Network { nodes, edges } = checked.into_inner();
            let dag = Checked::new(Dag { nodes, edges });
            assert_eq!(dag.is_ok(), (0..n).all(|i| !paths[i][i]));
        }
    }
    assert_eq!(cases, 1570);
}

#[test]
fn a_witness_is_checked_against_the_requested_entry_and_original_edges() {
    let data = "Network { a: City b: City c: City b -> c a -> b }";
    let checked = graaf::from_str::<Network>(data).unwrap();
    let proof = checked.reachability_from(0).unwrap();
    assert_eq!(proof.tree_edges, [1, 0]);
    assert!(proof.verify(checked.graph(), 0));
    assert!(!proof.verify(checked.graph(), 1));
    assert!(checked.reachability_from(usize::MAX).is_err());
    for tree_edges in [vec![0, 1], vec![1, 1], vec![0, 0]] {
        assert!(!Reachability { tree_edges }.verify(checked.graph(), 0));
    }
    let mut rewritten = checked.into_inner();
    rewritten.edges[0].to = "a".into();
    assert!(!proof.verify(&rewritten, 0));
}

#[test]
fn a_long_chain_checks_without_recursive_graph_traversals() {
    let count = 50_000;
    let nodes = (0..count)
        .map(|n| Vertex {
            id: format!("n{n}"),
            kind: Class::City,
        })
        .collect();
    let edges = (1..count)
        .map(|n| Link {
            from: format!("n{}", n - 1),
            to: format!("n{n}"),
        })
        .collect();
    let checked = Checked::new(Dag { nodes, edges }).unwrap();
    assert_eq!(checked.index_bytes(), 4 * (count + 1) + 8 * (count - 1));
    assert!(
        checked
            .reachability_from(0)
            .unwrap()
            .verify(checked.graph(), 0)
    );
}
