//! Component-wise flow solving shared by every allocator strategy.

mod partition;
mod serve;

use crate::alloc::{AllocInput, Allocation, Wait};
use crate::route::{Cut, Method, Routes};
use crate::shared::Pools;
use crate::supplies::Supplies;
use crate::types::*;
pub(crate) use partition::Partition;
use partition::{Event, History};
pub(crate) use serve::{serve, serve_at, Ports};

#[derive(Clone, Copy)]
enum Supply {
    Source(usize),
    Store(usize),
}

pub(crate) fn allocate(input: &AllocInput, method: Method) -> Allocation {
    allocate_within(input, method, u64::MAX).expect("an unlimited search finishes")
}

/// 同 `allocate`，但查找步数超过 `budget` 就放弃。
pub(crate) fn allocate_within(
    input: &AllocInput,
    method: Method,
    budget: u64,
) -> Option<Allocation> {
    let mut routes = Routes::new(input.spec, input.topo, method);
    run(input, &mut routes, budget, None, &mut History::default())
}

/// 同优先级时，先按电源下标，再按储能下标。缓存决策时要给暂时没电的端口留位。
fn priority(spec: &GridSpec, include: impl Fn(&Supply) -> bool) -> Vec<Supply> {
    let mut order = Vec::with_capacity(spec.sources.len() + spec.stores.len());
    order.extend(
        (0..spec.sources.len())
            .map(Supply::Source)
            .chain((0..spec.stores.len()).map(Supply::Store))
            .filter(include),
    );
    order.sort_by_key(|s| match *s {
        Supply::Source(i) => spec.sources[i].priority,
        Supply::Store(i) => spec.stores[i].priority,
    });
    order
}

fn run(
    input: &AllocInput,
    routes: &mut Routes,
    budget: u64,
    ranked: Option<&[Supply]>,
    history: &mut History,
) -> Option<Allocation> {
    let (spec, topo) = (input.spec, input.topo);
    let capped = |avail: Power, max: Power, port: &Port, ok: bool| {
        if ok {
            avail.min(max).min(port.capacity())
        } else {
            0
        }
    };
    let mut sources: Vec<Power> = spec
        .sources
        .iter()
        .enumerate()
        .map(|(i, s)| {
            capped(
                input.source_avail[i],
                s.max_output,
                &s.port,
                topo.source_status[i] == TermStatus::Ok,
            )
        })
        .collect();
    let mut stores: Vec<Power> = spec
        .stores
        .iter()
        .enumerate()
        .map(|(i, s)| {
            capped(
                input.store_avail[i],
                Power::MAX,
                &s.port,
                topo.store_status[i] == TermStatus::Ok,
            )
        })
        .collect();
    let mut source_out = vec![0; sources.len()];
    let mut store_out = vec![0; stores.len()];
    let mut trial = Vec::new();
    let live = |s: &Supply| match *s {
        Supply::Source(i) => sources[i] != 0,
        Supply::Store(i) => stores[i] != 0,
    };
    let fresh;
    let order = match ranked {
        Some(all) => all,
        None => {
            fresh = priority(spec, live);
            &fresh
        }
    };
    // 多端口储能的几个口共用一份放电限额，单端口电网里这张表为空。
    let mut pools = Pools::discharge(input);
    let mut active = Supplies::new(spec.nodes, order.len());
    for (rank, supply) in order.iter().enumerate() {
        if ranked.is_some() && !live(supply) {
            continue;
        }
        let node = match *supply {
            Supply::Source(i) => spec.sources[i].port.node,
            Supply::Store(i) => spec.stores[i].port.node,
        };
        let root = routes.root(node);
        active.append(root, rank);
        if let Supply::Store(i) = *supply {
            pools.join(i, rank, root);
        }
    }
    let loads = serve(input, |load| {
        // 超预算后剩下的申请直接跳过，结果整个丢弃。
        if routes.spent > budget {
            return Wait::SourceShort;
        }
        trial.clear();
        let mut need = load.demand;
        let root = routes.root(load.port.node);
        if let Some(wait) = history.replay(root, &mut active) {
            return wait;
        }
        let (mut failure, mut asked) = (None, false);
        for rank in active.local(root) {
            if need == 0 {
                break;
            }
            let supply = order[rank];
            let (node, have) = match supply {
                Supply::Source(i) => (spec.sources[i].port.node, sources[i]),
                Supply::Store(i) => {
                    let drawn = trial.iter().filter_map(|&(r, moved, _)| match order[r] {
                        Supply::Store(j) => Some((j, moved)),
                        Supply::Source(_) => None,
                    });
                    (spec.stores[i].port.node, pools.cap(i, stores[i], drawn))
                }
            };
            // 同一储能的另一个口已把限额用完。
            if have == 0 {
                continue;
            }
            if have < need && active.single(root) {
                if let Some(reason) = routes.shortfall(load.port.node, node, have) {
                    if reason != Wait::SourceShort {
                        failure = Some((rank, reason));
                        asked = false;
                    }
                    break;
                }
            }
            let (moved, cut) = routes.push(load.port.node, node, have.min(need));
            if moved > 0 {
                trial.push((rank, moved, moved == have));
            }
            need -= moved;
            if moved == 0 || !matches!(cut, None | Some(Cut::NoPath)) {
                let known = match cut {
                    Some(Cut::Link(edge)) => Wait::Link(edge),
                    _ => Wait::NoPath,
                };
                failure = Some((rank, known));
                asked = cut == Some(Cut::Ask);
            }
        }
        if asked && need > 0 {
            if let (Some((_, wait)), Some(edge)) = (&mut failure, routes.reason()) {
                *wait = Wait::Link(edge);
            }
        }
        routes.finish_batch(need == 0);
        if need == 0 {
            routes.consumed(root);
            for &(rank, moved, exhausted) in &trial {
                match order[rank] {
                    Supply::Source(i) => {
                        sources[i] -= moved;
                        source_out[i] += moved;
                        if exhausted {
                            active.exhaust(root, rank);
                            history.record(root, Event::Spent(rank));
                        }
                    }
                    Supply::Store(i) => {
                        stores[i] -= moved;
                        store_out[i] += moved;
                        // 共用限额的口按自己的余量判断，限额见底在下面一起撤。
                        let own = pools.take(i, moved);
                        if exhausted && (!own || stores[i] == 0) {
                            active.exhaust(root, rank);
                            history.record(root, Event::Spent(rank));
                        }
                    }
                }
            }
            pools.settle(|rank, root, empty| {
                // 限额变了，各口所在连通块缓存的短缺原因作废。
                routes.consumed(root);
                let Supply::Store(i) = order[rank] else {
                    return;
                };
                if empty && stores[i] != 0 {
                    stores[i] = 0;
                    active.exhaust(root, rank);
                }
            });
            history.record(root, Event::Granted);
            Wait::None
        } else {
            history.record(root, Event::Denied(failure));
            active.wait(root, failure)
        }
    });

    // Surplus charges stores, lowest index first. Stores never feed stores.
    routes.begin_charging();
    let mut store_in = vec![0; spec.stores.len()];
    let mut rooms = Pools::charge(input);
    for (i, store) in spec.stores.iter().enumerate() {
        if topo.store_status[i] != TermStatus::Ok {
            continue;
        }
        let root = routes.root(store.port.node);
        if history.reused(root) {
            continue;
        }
        let own = input.store_room[i].min(store.port.capacity());
        let mut want = rooms.cap(i, own, std::iter::empty());
        for rank in active.local(root) {
            let Supply::Source(s) = order[rank] else {
                continue;
            };
            let allowed =
                spec.sources[s].kind == SourceKind::Free || store.charge == ChargeMode::Any;
            if want == 0 || sources[s] == 0 || !allowed {
                continue;
            }
            let cap = sources[s].min(want);
            let (moved, _) = routes.push(store.port.node, spec.sources[s].port.node, cap);
            routes.finish_batch(true);
            sources[s] -= moved;
            source_out[s] += moved;
            want -= moved;
            store_in[i] += moved;
        }
        rooms.take(i, store_in[i]);
        if routes.spent > budget {
            break;
        }
    }
    if routes.spent > budget {
        return None;
    }
    Some(Allocation {
        loads,
        source_out,
        store_out,
        store_in,
        link_used: routes.usage(),
    })
}
