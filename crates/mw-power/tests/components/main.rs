//! Differential oracle, DispatchCache, parallel dispatch, and perf tests.

mod gen;
mod oracle;

use gen::{gen_case, Rng};
use mw_power::*;
use oracle::oracle_alloc;
use std::time::Instant;

struct ParExec;
impl PageExecutor for ParExec {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        let mut chunks: Vec<_> = data
            .chunks_mut(page_size)
            .enumerate()
            .map(|(i, c)| (i * page_size, c))
            .collect();
        std::thread::scope(|s| {
            let handles: Vec<_> = chunks
                .iter_mut()
                .rev()
                .map(|(start, c)| {
                    let st = *start;
                    let f = &f;
                    s.spawn(move || f(st, c))
                })
                .collect();
            for h in handles {
                h.join().unwrap();
            }
        });
    }
}

#[test]
fn differential_oracle_600_cases() {
    let mut rng = Rng(0x2026_1049_beef_cafe);
    let mut cache = DispatchCache::new();
    let par = ParExec;
    for case in 0..600 {
        let (grid, loads) = gen_case(&mut rng, case);
        for greedy in [false, true] {
            let alloc: &dyn Allocator = if greedy {
                &GreedyAllocator
            } else {
                &FlowAllocator
            };
            let got = grid.allocate(alloc, &loads);
            let want = oracle_alloc(&grid, &loads, greedy);
            let g_gr: Vec<_> = got.loads.iter().map(|r| r.granted).collect();
            let w_gr: Vec<_> = want.loads.iter().map(|r| r.granted).collect();
            assert_eq!(g_gr, w_gr, "case {case} greedy={greedy} granted mismatch");
            assert_eq!(got.source_out, want.source_out, "case {case} source_out");
            assert_eq!(got.store_out, want.store_out, "case {case} store_out");
            assert_eq!(got.store_in, want.store_in, "case {case} store_in");
            assert_eq!(got.link_used, want.link_used, "case {case} link_used");
            assert_eq!(
                grid.allocate_cached(alloc, &loads, &mut cache),
                got,
                "cache cold case {case}"
            );
            assert_eq!(
                grid.allocate_cached(alloc, &loads, &mut cache),
                got,
                "cache warm case {case}"
            );
            assert_eq!(
                grid.allocate_parallel(alloc, &loads, &par),
                got,
                "parallel case {case}"
            );
        }
    }
}

#[test]
fn cache_sync_clone_and_no_path_rule() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<DispatchCache>();
    let spec = GridSpec {
        nodes: 3,
        links: vec![Link {
            a: 0,
            b: 1,
            kind: LinkKind::Cable { rated_tier: 0 },
            capacity: 100,
        }],
        sources: vec![Source {
            port: Port {
                node: 0,
                tier: 1,
                width: 1,
                seq: 0,
            },
            kind: SourceKind::Fuel,
            priority: 0,
            max_output: 10,
        }],
        stores: vec![],
    };
    let mut g1 = Grid::new(spec);
    let mut g2 = g1.clone();
    g1.add_fuel(0, 1000);
    g2.add_fuel(0, 0);
    let loads = [
        LoadReq {
            id: 0,
            port: Port {
                node: 1,
                tier: 1,
                width: 1,
                seq: 1,
            },
            min_tier: 0,
            demand: 5,
        },
        LoadReq {
            id: 1,
            port: Port {
                node: 0,
                tier: 1,
                width: 1,
                seq: 2,
            },
            min_tier: 0,
            demand: 5,
        },
    ];
    let mut cache = DispatchCache::new();
    let a1 = g1.allocate_cached(&FlowAllocator, &loads, &mut cache);
    assert_eq!(a1.loads[0].wait, Wait::NoPath);
    assert_eq!(a1.loads[1].granted, 5);
    let a2 = g2.allocate_cached(&FlowAllocator, &loads, &mut cache);
    assert_eq!(a2.loads[0].wait, Wait::NoPath);
    assert_eq!(a2.loads[1].wait, Wait::SourceShort);
    g1.advance(&a1, 1);
    assert_eq!(g1.allocate_cached(&FlowAllocator, &loads, &mut cache), a1);
    assert_eq!(
        g1.allocate_cached(&GreedyAllocator, &loads, &mut cache)
            .loads[1]
            .granted,
        5
    );
}

#[test]
fn perf_trunk_2000_and_star_400() {
    let build_trunk = |cap: Power, avail: Power| {
        let sources: Vec<_> = (0..100)
            .map(|g| Source {
                port: Port {
                    node: g * 20,
                    tier: 2,
                    width: 10,
                    seq: g as u32,
                },
                kind: SourceKind::Free,
                priority: 0,
                max_output: avail,
            })
            .collect();
        let links: Vec<_> = (0..1999)
            .map(|i| Link {
                a: i,
                b: i + 1,
                kind: LinkKind::Cable { rated_tier: 2 },
                capacity: cap,
            })
            .collect();
        let mut grid = Grid::new(GridSpec {
            nodes: 2000,
            links,
            sources,
            stores: vec![],
        });
        for g in 0..100 {
            grid.set_free_output(g, avail);
        }
        let loads: Vec<_> = (0..2000)
            .map(|i| LoadReq {
                id: i,
                port: Port {
                    node: i,
                    tier: 2,
                    width: 1,
                    seq: 1000 + i as u32,
                },
                min_tier: 0,
                demand: 10,
            })
            .collect();
        (grid, loads)
    };
    let (u_grid, u_loads) = build_trunk(100_000, 250);
    let t0 = Instant::now();
    let ua = u_grid.dispatch(&u_loads);
    let u_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(ua.loads.iter().filter(|r| r.granted == 10).count(), 2000);
    let (s_grid, s_loads) = build_trunk(50, 250);
    let t1 = Instant::now();
    let _sa = s_grid.dispatch(&s_loads);
    let s_ms = t1.elapsed().as_secs_f64() * 1000.0;

    let s_links: Vec<_> = (1..=400)
        .map(|i| Link {
            a: 0,
            b: i,
            kind: LinkKind::Cable { rated_tier: 2 },
            capacity: 50,
        })
        .collect();
    let mut star = Grid::new(GridSpec {
        nodes: 401,
        links: s_links,
        sources: vec![Source {
            port: Port {
                node: 0,
                tier: 2,
                width: 255,
                seq: 0,
            },
            kind: SourceKind::Free,
            priority: 0,
            max_output: 10_000,
        }],
        stores: vec![],
    });
    star.set_free_output(0, 10_000);
    let star_loads: Vec<_> = (0..400)
        .map(|i| LoadReq {
            id: i,
            port: Port {
                node: i + 1,
                tier: 2,
                width: 1,
                seq: 1 + i as u32,
            },
            min_tier: 0,
            demand: 10,
        })
        .collect();
    let t2 = Instant::now();
    let sa = star.dispatch(&star_loads);
    let star_ms = t2.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(sa.loads.iter().filter(|r| r.granted == 10).count(), 400);
    eprintln!("perf: trunk_unsat={u_ms:.3}ms trunk_sat={s_ms:.3}ms star_400={star_ms:.3}ms");
    if !cfg!(debug_assertions) {
        assert!(u_ms < 50.0, "trunk_unsat too slow: {u_ms:.3}ms");
        assert!(s_ms < 50.0, "trunk_sat too slow: {s_ms:.3}ms");
        assert!(star_ms < 5.0, "star_400 too slow: {star_ms:.3}ms");
    }
}
