//! Incremental route search equivalence tests against fresh searches.

use super::{Cut, Method, Routes};
use crate::{build_topology, GridSpec, Link, LinkKind, Port, Source, SourceKind};

fn roll(state: &mut u64, n: u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state % n
}

/// Going on with the last search moves the same power along the same links, and gives
/// the same reasons, as searching from scratch for every supply.
#[test]
fn a_continued_search_finds_what_a_fresh_one_does() {
    let (mut cut, mut full) = (0, 0);
    for seed in 1..1_500_u64 {
        let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let (w, h) = (2 + roll(&mut s, 5) as usize, 2 + roll(&mut s, 5) as usize);
        let nodes = w * h;
        let mut links = Vec::new();
        for n in 0..nodes {
            for (ok, to) in [(n % w + 1 < w, n + 1), (n + w < nodes, n + w)] {
                if ok && roll(&mut s, 8) > 0 {
                    let diode = roll(&mut s, 12) == 0;
                    let (a, b) = if roll(&mut s, 2) == 0 {
                        (n, to)
                    } else {
                        (to, n)
                    };
                    let kind = if diode {
                        LinkKind::Diode
                    } else {
                        LinkKind::Cable { rated_tier: 1 }
                    };
                    let capacity = roll(&mut s, 9) * 4;
                    links.push(Link {
                        a,
                        b,
                        kind,
                        capacity,
                    });
                }
            }
        }
        let port = |node| Port {
            node,
            tier: 1,
            width: 1,
            seq: node as u32,
        };
        let source = |node| Source {
            port: port(node),
            priority: 0,
            kind: SourceKind::Free,
            max_output: 32,
        };
        let spec = GridSpec {
            nodes,
            links,
            sources: (0..nodes).map(source).collect(),
            stores: vec![],
        };
        let topo = build_topology(&spec);
        let method = [Method::Flow, Method::Greedy][usize::from(roll(&mut s, 4) == 0)];
        let mut kept = Routes::new(&spec, &topo, method);
        let mut plain = Routes::new(&spec, &topo, method);
        plain.afresh = true;
        for round in 0..12 {
            if round == 8 {
                kept.begin_charging();
                plain.begin_charging();
            }
            let from = roll(&mut s, nodes as u64) as usize;
            for _ in 0..6 {
                let to = roll(&mut s, nodes as u64) as usize;
                let cap = 1 + roll(&mut s, 20);
                let got = kept.push(from, to, cap);
                assert_eq!(got, plain.push(from, to, cap), "seed {seed} round {round}");
                if got.1 == Some(Cut::Ask) && round < 8 {
                    // Asked at once by one, only when a later change forces it by the other.
                    assert!(plain.reason().is_some(), "seed {seed} round {round}");
                    cut += 1;
                }
                full += usize::from(got.0 == cap);
            }
            assert_eq!(kept.reason(), plain.reason(), "seed {seed} round {round}");
            let accepted = roll(&mut s, 3) > 0;
            kept.finish_batch(accepted);
            plain.finish_batch(accepted);
            assert_eq!(kept.flow, plain.flow, "seed {seed} round {round}");
        }
        assert!(kept.spent <= plain.spent);
    }
    assert!(cut > 1_000 && full > 10_000, "{cut} {full}");
}
