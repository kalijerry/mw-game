//! Seeded random grid generator covering trees, trunks, cycles, transformers, and stores.

use mw_power::*;

pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 17) % n
    }
}

pub(crate) fn gen_case(rng: &mut Rng, case: usize) -> (Grid, Vec<LoadReq>) {
    let nodes = 2 + rng.next(14) as usize;
    let mut links = Vec::new();
    let mode = case % 6;
    if mode == 0 || mode == 1 {
        for i in 1..nodes {
            let p = if mode == 1 {
                i - 1
            } else {
                rng.next(i as u64) as usize
            };
            let cap = if case % 30 == 0 {
                Power::MAX
            } else {
                1 + rng.next(12)
            };
            let kind = if rng.next(6) == 0 {
                LinkKind::Transformer { high_tier: 2 }
            } else {
                LinkKind::Cable {
                    rated_tier: 1 + rng.next(2) as u8,
                }
            };
            links.push(Link {
                a: p,
                b: i,
                kind,
                capacity: cap,
            });
        }
    } else if mode == 2 || mode == 3 {
        let m = nodes + rng.next(nodes as u64 * 2) as usize;
        for _ in 0..m {
            let a = rng.next(nodes as u64) as usize;
            let b = rng.next(nodes as u64) as usize;
            let cap = 1 + rng.next(8);
            links.push(Link {
                a,
                b,
                kind: LinkKind::Cable {
                    rated_tier: 1 + rng.next(2) as u8,
                },
                capacity: cap,
            });
        }
    } else {
        let m = rng.next(nodes as u64 * 2) as usize;
        for _ in 0..m {
            let a = rng.next(nodes as u64) as usize;
            let b = rng.next(nodes as u64) as usize;
            let kind = match rng.next(5) {
                0 => LinkKind::Transformer { high_tier: 2 },
                1 => LinkKind::Cable { rated_tier: 0 },
                _ => LinkKind::Cable { rated_tier: 2 },
            };
            links.push(Link {
                a,
                b,
                kind,
                capacity: 1 + rng.next(10),
            });
        }
    }
    let n_src = 1 + rng.next(5) as usize;
    let n_st = rng.next(4) as usize;
    let mut seq = 0u32;
    let sources: Vec<_> = (0..n_src)
        .map(|_| {
            seq += 1;
            let tier = if mode >= 4 { 1 + rng.next(2) as u8 } else { 1 };
            let max_output = if case % 30 == 0 {
                Power::MAX / 2
            } else {
                rng.next(15)
            };
            Source {
                port: Port {
                    node: rng.next(nodes as u64) as usize,
                    tier,
                    width: 1 + rng.next(2) as u8,
                    seq,
                },
                kind: if rng.next(2) == 0 {
                    SourceKind::Free
                } else {
                    SourceKind::Fuel
                },
                priority: rng.next(3) as u8,
                max_output,
            }
        })
        .collect();
    let stores: Vec<_> = (0..n_st)
        .map(|_| {
            seq += 1;
            let tier = if mode >= 4 { 1 + rng.next(2) as u8 } else { 1 };
            Store {
                port: Port {
                    node: rng.next(nodes as u64) as usize,
                    tier,
                    width: 1 + rng.next(2) as u8,
                    seq,
                },
                capacity: 20,
                leak: 0,
                charge: if rng.next(2) == 0 {
                    ChargeMode::FreeOnly
                } else {
                    ChargeMode::Any
                },
                priority: rng.next(3) as u8,
            }
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores,
    });
    for i in 0..n_src {
        let m = grid.spec().sources[i].max_output;
        match grid.spec().sources[i].kind {
            SourceKind::Free => grid.set_free_output(i, m),
            SourceKind::Fuel => grid.add_fuel(i, m),
        }
    }
    for i in 0..n_st {
        grid.set_stored(i, rng.next(21));
    }
    let n_loads = rng.next(12) as usize;
    let loads: Vec<_> = (0..n_loads)
        .map(|id| {
            let shared = id > 0 && rng.next(4) == 0;
            let node = rng.next(nodes as u64) as usize;
            let pseq = if shared { 1 } else { seq + 1 + id as u32 };
            let tier = if mode >= 4 { 1 + rng.next(2) as u8 } else { 2 };
            LoadReq {
                id,
                port: Port {
                    node,
                    tier,
                    width: 1 + rng.next(2) as u8,
                    seq: pseq,
                },
                min_tier: if mode >= 4 { rng.next(2) as u8 } else { 0 },
                demand: if case % 30 == 0 {
                    1 + rng.next(100)
                } else {
                    rng.next(12)
                },
            }
        })
        .collect();
    (grid, loads)
}
