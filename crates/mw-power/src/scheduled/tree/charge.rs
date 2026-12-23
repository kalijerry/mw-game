//! Surplus sources charge stores, lowest store index first, as the full solver
//! does. Charging only adds to link use, so a full cable stays full and a
//! drained source stays drained: what a store can reach only ever shrinks.

use super::dispatch::Supply;
use super::regions::Regions;
use super::residual::Residual;
use super::{Terminal, Tree};
use crate::shared::Pools;
use crate::{AllocInput, Allocation, ChargeMode, Power, SourceKind, TermStatus};

pub(super) fn charge(
    tree: &Tree,
    input: &AllocInput,
    supplies: &mut [Supply],
    used: &mut [i64],
    out: &mut Allocation,
) {
    let want = |i: usize| {
        let store = &input.spec.stores[i];
        if input.topo.store_status[i] != TermStatus::Ok {
            return 0;
        }
        input.store_room[i].min(store.port.capacity())
    };
    let class = |i: usize| usize::from(input.spec.stores[i].charge != ChargeMode::Any);
    let branches = &tree.compact.branches;
    // Which kinds of source still have something left on each network.
    let mut spare = vec![[false; 2]; tree.compact.roots.len()];
    for s in supplies.iter().filter(|s| s.left != 0) {
        if let Terminal::Source(i) = s.terminal {
            let found = &mut spare[branches[s.node].root as usize];
            found[0] = true;
            found[1] |= input.spec.sources[i].kind == SourceKind::Free;
        }
    }
    let root = |i: usize| branches[tree.place(input.spec.stores[i].port.node)].root as usize;
    let mut hungry: Vec<usize> = (0..input.spec.stores.len())
        .filter(|&i| want(i) != 0)
        .collect();
    hungry.retain(|&i| spare[root(i)][class(i)]);
    if hungry.is_empty() {
        return;
    }
    let mut wanted = vec![false; tree.compact.roots.len()];
    for &i in &hungry {
        wanted[root(i)] = true;
    }
    // 只有这几张电网要算，别的不碰。
    let networks: Vec<_> = (tree.compact.roots.iter().zip(&wanted))
        .filter(|&(_, &wanted)| wanted)
        .map(|(&start, _)| start as usize..branches[start as usize].end as usize)
        .collect();
    let sources = supplies.iter().enumerate().rev().filter_map(|(rank, s)| {
        let Terminal::Source(i) = s.terminal else {
            return None;
        };
        let free = input.spec.sources[i].kind == SourceKind::Free;
        let there = s.left != 0 && wanted[branches[s.node].root as usize];
        there.then_some((rank as u32, s.node, free))
    });
    let mut regions = Regions::new(branches, &networks, used, supplies.len(), sources);
    let mut residual = Residual::new(tree.chains(), branches, &networks, used);
    let mut full = Vec::new();
    // 同一储能的几个口共用一份充电限额。
    let mut rooms = Pools::charge(input);
    for i in hungry {
        let mut want = rooms.cap(i, want(i), std::iter::empty());
        let node = tree.place(input.spec.stores[i].port.node);
        while want > 0 {
            let Some(rank) = regions.first(node, class(i), supplies) else {
                break;
            };
            let s = &mut supplies[rank];
            let Terminal::Source(source) = s.terminal else {
                unreachable!("only sources charge");
            };
            let moved = residual.limit(node, s.node, want.min(s.left) as i64);
            debug_assert!(moved > 0);
            residual.spend(moved, &mut full);
            let moved = moved as Power;
            s.left -= moved;
            for at in full.drain(..) {
                regions.close(at as usize, supplies);
            }
            want -= moved;
            out.source_out[source] += moved;
            out.store_in[i] += moved;
        }
        rooms.take(i, out.store_in[i]);
    }
    residual.finish();
}
