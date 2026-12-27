//! 解一次冷量网络。

use crate::net::{draw, label, route, touching, Node};
use crate::{Cell, Grade, Pipe};
use std::collections::BTreeMap;

/// 一台出冷的设备。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// 所在格。
    pub at: Cell,
    /// 出哪一档。
    pub grade: Grade,
    /// 每秒最多出多少冷量。
    pub capacity: u64,
}

/// 一个要冷量的用户。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    /// 所在格。
    pub at: Cell,
    /// 要哪一档。
    pub grade: Grade,
    /// 满负荷时每秒要多少冷量。
    pub demand: u64,
    /// 小的先分。
    pub priority: u8,
}

/// 没分够的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    /// 没贴着任何管子。
    NoPipe,
    /// 贴着的管网上没有这一档的冷源。
    NoSource,
    /// 管网接了两档冷源。
    Mixed,
    /// 冷源减去漏损后不够分。
    Supply,
    /// 途中管径不够。
    Bore,
}

/// 一个用户分到的结果，次序同传入的 `loads`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    /// 每秒分到多少。
    pub granted: u64,
    /// 占需求的千分比；需求为零时是 1000。
    pub permille: u16,
    /// 不足时的原因。
    pub short: Option<Short>,
}

/// 一张管网的账。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Net {
    /// 这张网里坐标最小的管子格。
    pub first: Cell,
    /// 走哪一档；没有冷源或两档混接时为 `None`。
    pub grade: Option<Grade>,
    /// 冷源合计（每台不超过它出口那格的流量）。
    pub capacity: u64,
    /// 管线漏掉多少。
    pub leak: u64,
    /// 用户合计要多少。
    pub demand: u64,
    /// 实际送到多少。
    pub granted: u64,
}

/// [`solve`] 的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Solution {
    /// 每个用户一项。
    pub loads: Vec<Supply>,
    /// 每张管网一项，按 [`Net::first`] 排序。
    pub nets: Vec<Net>,
}

/// 记下每张网的档位和冷源合计，返回混接的网和各冷源出口。
fn feed(
    nodes: &BTreeMap<Cell, Node>,
    nets: &mut [Net],
    sources: &[Source],
) -> (Vec<bool>, Vec<Cell>) {
    let mut sorted: Vec<&Source> = sources.iter().collect();
    sorted.sort_by_key(|s| (s.at, s.grade, s.capacity));
    let mut mixed = vec![false; nets.len()];
    let mut mouths = Vec::new();
    for source in sorted {
        let Some(mouth) = touching(nodes, source.at).next() else {
            continue;
        };
        let node = &nodes[&mouth];
        let net = &mut nets[node.net];
        mixed[node.net] |= net.grade.is_some_and(|g| g != source.grade);
        net.grade = Some(source.grade);
        net.capacity = net
            .capacity
            .saturating_add(source.capacity.min(node.pipe.flow()));
        mouths.push(mouth);
    }
    for (net, _) in nets.iter_mut().zip(&mixed).filter(|(_, &m)| m) {
        net.grade = None;
        net.capacity = 0;
    }
    (mixed, mouths)
}

/// 按 `pipes`、`sources` 和 `loads` 分冷量。同一格给两个管子时调用方先去重。
pub fn solve(pipes: &BTreeMap<Cell, Pipe>, sources: &[Source], loads: &[Load]) -> Solution {
    let (mut nodes, mut nets) = label(pipes);
    let (mixed, mouths) = feed(&nodes, &mut nets, sources);
    route(&mut nodes, &mouths);
    for node in nodes.values() {
        let net = &mut nets[node.net];
        if let Some(grade) = net.grade {
            net.leak = net.leak.saturating_add(node.pipe.leak(grade));
        }
    }

    let none = |short| Supply {
        granted: 0,
        permille: 0,
        short: Some(short),
    };
    let mut out = vec![none(Short::NoPipe); loads.len()];
    // 每组是同一张网、同一优先级的用户：(下标, 接入格)。
    let mut groups: BTreeMap<(usize, u8), Vec<(usize, Cell)>> = BTreeMap::new();
    let mut order: Vec<usize> = (0..loads.len()).collect();
    order.sort_by_key(|&i| (loads[i].at, loads[i].grade, loads[i].demand));
    for i in order {
        let load = &loads[i];
        if load.demand == 0 {
            out[i] = Supply {
                granted: 0,
                permille: 1000,
                short: None,
            };
            continue;
        }
        let near = touching(&nodes, load.at).collect::<Vec<_>>();
        let tap = near
            .iter()
            .copied()
            .filter(|c| nets[nodes[c].net].grade == Some(load.grade))
            .min_by_key(|c| (nodes[c].dist, *c));
        match tap {
            Some(tap) => {
                let net = nodes[&tap].net;
                nets[net].demand = nets[net].demand.saturating_add(load.demand);
                groups
                    .entry((net, load.priority))
                    .or_default()
                    .push((i, tap));
            }
            None if near.iter().any(|c| mixed[nodes[c].net]) => out[i] = none(Short::Mixed),
            None if !near.is_empty() => out[i] = none(Short::NoSource),
            None => {}
        }
    }

    let mut left: Vec<u64> = nets
        .iter()
        .map(|n| n.capacity.saturating_sub(n.leak))
        .collect();
    for ((net, _), members) in groups {
        let total: u128 = members
            .iter()
            .map(|&(i, _)| u128::from(loads[i].demand))
            .sum();
        let pool = u128::from(left[net]).min(total);
        for (i, tap) in members {
            let demand = loads[i].demand;
            // 商不超过 `demand`，放得进 u64。
            let share = (u128::from(demand) * pool / total) as u64;
            let granted = draw(&mut nodes, tap, share);
            left[net] -= granted;
            nets[net].granted += granted;
            let short = if granted == demand {
                None
            } else if granted < share {
                Some(Short::Bore)
            } else {
                Some(Short::Supply)
            };
            out[i] = Supply {
                granted,
                permille: (u128::from(granted) * 1000 / u128::from(demand)) as u16,
                short,
            };
        }
    }
    Solution { loads: out, nets }
}
