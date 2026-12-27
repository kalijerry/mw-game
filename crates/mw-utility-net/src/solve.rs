//! 一秒里各站进出多少。

use crate::net::{self, Nodes};
use crate::{Cell, Class, Pipe, FULL_PERMILLE, RESERVE_PERMILLE};
use std::collections::{BTreeMap, BTreeSet};

/// 进口站：手上有多少要送出去。
#[derive(Clone, Copy, Debug)]
pub struct Inlet {
    /// 位置。
    pub at: Cell,
    /// 流体编号。
    pub fluid: u32,
    /// 这一秒能交出多少。
    pub ml: u64,
}

/// 出口站：还能装多少。
#[derive(Clone, Copy, Debug)]
pub struct Outlet {
    /// 位置。
    pub at: Cell,
    /// 罐里已经有的流体；只收同一种。空罐是 `None`。
    pub holds: Option<u32>,
    /// 这一秒能收多少。
    pub space: u64,
    /// 优先级，小的先分。
    pub priority: u8,
}

/// 气柜。
#[derive(Clone, Copy, Debug)]
pub struct Holder {
    /// 位置。
    pub at: Cell,
    /// 存着的流体；空柜是 `None`。
    pub fluid: Option<u32>,
    /// 存量。
    pub stored: u64,
    /// 容量。
    pub capacity: u64,
}

/// 一个出口拿不满的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    /// 没接上管廊。
    NoPipe,
    /// 这张网上没有供方。
    NoSource,
    /// 混了两种流体，或这种流体管廊送不了。
    Mixed,
    /// 供方给的不够。
    Supply,
    /// 沿路管径不够。
    Bore,
}

/// 一张网这一秒的账。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Net {
    /// 走的流体；没有或混了是 `None`。
    pub fluid: Option<u32>,
    /// 进口站交出的量。
    pub taken: u64,
    /// 送到出口站的量。
    pub delivered: u64,
    /// 路上损失的量。
    pub lost: u64,
}

/// [`solve`] 的结果，各数组和传入的顺序对应。
#[derive(Clone, Debug, Default)]
pub struct Flow {
    /// 每个进口交出多少。
    pub taken: Vec<u64>,
    /// 每个出口收到多少、什么流体、拿不满的原因。
    pub given: Vec<(u64, Option<u32>, Option<Short>)>,
    /// 每个气柜结束时的存量和流体。
    pub stored: Vec<(u64, Option<u32>)>,
    /// 每个气柜要放空多少（已从存量里扣掉）。
    pub vented: Vec<u64>,
    /// 每张网的账。
    pub nets: Vec<Net>,
}

struct Stations<'a> {
    inlets: &'a [Inlet],
    outlets: &'a [Outlet],
    holders: &'a [Holder],
}

/// 按管廊和各站现状分这一秒的流量。`class` 返回 `None` 的流体管廊送不了。
pub fn solve(
    pipes: &BTreeMap<Cell, Pipe>,
    class: impl Fn(u32) -> Option<Class>,
    inlets: &[Inlet],
    outlets: &[Outlet],
    holders: &[Holder],
) -> Flow {
    let (mut nodes, count) = net::label(pipes);
    let mut flow = Flow {
        taken: vec![0; inlets.len()],
        given: vec![(0, None, Some(Short::NoPipe)); outlets.len()],
        stored: holders.iter().map(|h| (h.stored, h.fluid)).collect(),
        vented: vec![0; holders.len()],
        nets: vec![Net::default(); count],
    };
    let all = Stations {
        inlets,
        outlets,
        holders,
    };
    for net in 0..count {
        one(&mut nodes, net, &all, &class, &mut flow);
    }
    flow
}

/// 一个站接到哪张网的哪一格。
fn attach(nodes: &Nodes, at: Cell, net: usize) -> Option<Cell> {
    let first = net::touching(nodes, at).min_by_key(|c| nodes[c].net)?;
    (nodes[&first].net == net).then_some(first)
}

fn one(
    nodes: &mut Nodes,
    net: usize,
    all: &Stations,
    class: &impl Fn(u32) -> Option<Class>,
    flow: &mut Flow,
) {
    // 同一张网上的站，按位置排好：`(位置, 下标, 接入的管子格)`。
    let on = |ats: Vec<Cell>| -> Vec<(Cell, usize, Cell)> {
        let found = ats.into_iter().enumerate();
        let mut here: Vec<_> = found
            .filter_map(|(i, at)| Some((at, i, attach(nodes, at, net)?)))
            .collect();
        here.sort();
        here
    };
    let inlets = on(all.inlets.iter().map(|s| s.at).collect());
    let outlets = on(all.outlets.iter().map(|s| s.at).collect());
    let holders = on(all.holders.iter().map(|s| s.at).collect());
    let supplying = inlets.iter().filter(|s| all.inlets[s.1].ml > 0);
    let storing = holders.iter().filter(|s| all.holders[s.1].stored > 0);
    let fluids: BTreeSet<u32> = supplying
        .clone()
        .map(|s| all.inlets[s.1].fluid)
        .chain(storing.clone().filter_map(|s| all.holders[s.1].fluid))
        .collect();
    let mut fluid = fluids.first().copied();
    let kind = fluid.and_then(class);
    let why = match (fluids.len(), kind) {
        (0, _) => Some(Short::NoSource),
        (1, Some(_)) => None,
        _ => Some(Short::Mixed),
    };
    if why.is_some() {
        fluid = None;
    }
    for s in &outlets {
        flow.given[s.1] = (0, fluid, why);
    }
    let (Some(fluid), Some(kind), None) = (fluid, kind, why) else {
        return;
    };
    let roots: Vec<Cell> = supplying.chain(storing).map(|s| s.2).collect();
    net::route(nodes, roots);
    let pipes = nodes.values().filter(|n| n.net == net);
    let leak = pipes.map(|n| n.pipe.leak(kind)).sum::<u64>().div_ceil(10);

    let pool: u64 = inlets.iter().map(|s| all.inlets[s.1].ml).sum();
    let line = |h: &Holder| h.capacity * RESERVE_PERMILLE / 1000;
    // 气柜高于低位线的部分谁都能用，低位线以下只给第 0 级。
    let mine = holders
        .iter()
        .filter(|s| all.holders[s.1].fluid == Some(fluid));
    let (mut spare, mut reserve) = (0, 0);
    for s in mine {
        let h = &all.holders[s.1];
        spare += h.stored.saturating_sub(line(h));
        reserve += h.stored.min(line(h));
    }
    let room: u64 = holders
        .iter()
        .map(|s| &all.holders[s.1])
        .filter(|h| h.fluid.is_none_or(|f| f == fluid))
        .map(|h| h.capacity.saturating_sub(h.stored))
        .sum();
    let wants = |i: usize| {
        let o = &all.outlets[i];
        o.holds.is_none_or(|f| f == fluid) && o.space > 0
    };
    if !outlets.iter().any(|s| wants(s.1)) && (room == 0 || pool == 0) {
        for s in &outlets {
            flow.given[s.1] = (0, Some(fluid), None);
        }
        return;
    }
    let lost_pool = leak.min(pool);
    let mut from_pool = pool - lost_pool;
    let lost_store = (leak - lost_pool).min(spare);
    let mut spare = spare - lost_store;
    let mut used_store = lost_store;

    let mut ranked: Vec<(u8, Cell, usize, Cell)> = outlets
        .iter()
        .map(|s| (all.outlets[s.1].priority, s.0, s.1, s.2))
        .collect();
    ranked.sort();
    let mut delivered = 0;
    for group in ranked.chunk_by(|a, b| a.0 == b.0) {
        let avail = from_pool + spare + if group[0].0 == 0 { reserve } else { 0 };
        let need = |i: usize| if wants(i) { all.outlets[i].space } else { 0 };
        let total: u64 = group.iter().map(|s| need(s.2)).sum();
        for &(_, _, i, cell) in group {
            let want = need(i);
            let fair = if total > avail {
                (u128::from(want) * u128::from(avail) / u128::from(total)) as u64
            } else {
                want
            };
            let got = net::send(nodes, cell, fair);
            let short = match () {
                _ if got < fair => Some(Short::Bore),
                _ if fair < want => Some(Short::Supply),
                _ => None,
            };
            flow.given[i] = (got, Some(fluid), short);
            delivered += got;
            let a = got.min(from_pool);
            from_pool -= a;
            let b = (got - a).min(spare);
            spare -= b;
            let c = got - a - b;
            reserve -= c;
            used_store += b + c;
        }
    }
    // 用掉的气柜存量按位置顺序扣；进口用不完的存回去。
    let mut taken = pool - from_pool;
    for s in &holders {
        let h = &all.holders[s.1];
        if h.fluid.is_some_and(|f| f != fluid) {
            continue;
        }
        let draw = used_store.min(h.stored);
        used_store -= draw;
        let mut stored = h.stored - draw;
        let fill = from_pool.min(h.capacity.saturating_sub(stored));
        stored += fill;
        from_pool -= fill;
        taken += fill;
        let high = h.capacity * FULL_PERMILLE / 1000;
        flow.vented[s.1] = stored.saturating_sub(high);
        stored = stored.min(high);
        flow.stored[s.1] = (stored, (stored > 0).then_some(fluid));
    }
    let mut left = taken;
    for s in &inlets {
        let give = left.min(all.inlets[s.1].ml);
        flow.taken[s.1] = give;
        left -= give;
    }
    flow.nets[net] = Net {
        fluid: Some(fluid),
        taken,
        delivered,
        lost: lost_pool + lost_store,
    };
}
