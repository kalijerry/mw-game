//! 按实际记录找瓶颈工位：每刻记下各组开了几台、缺什么、堵什么，记满一段游戏时间给一次结论。
//!
//! 只说是哪道工序、为什么，不说该怎么改。整厂停工（缺电、条件不足等）时不记，那时看停工原因。
//! 记录不入档：读档后重新记满一段才有结论。

use std::collections::BTreeMap;

use mw_plant_line::{Conditions, GroupId, Line, Res};

/// 记满这么多刻给一次结论（一分钟游戏时间）。
pub const WINDOW_TICKS: u64 = 1200;
/// 开工率到这个千分数算满负荷。
const FULL: u64 = 900;
/// 缺料或堵料占到这个千分数算主要原因。
const MOSTLY: u64 = 500;

/// 瓶颈的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// 台位几乎一直在开工，别的工序追不上它。
    Full,
    /// 厂里不产的料送得不够。
    Input(Res),
    /// 产物运不出去。
    Output(Res),
}

/// 一段记录得出的瓶颈。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bottleneck {
    /// 工位型号。
    pub model: String,
    /// 原因。
    pub cause: Cause,
    /// 这组工位的开工率百分数。
    pub load: u8,
    /// 有几道工序在等它的产物。
    pub waiters: usize,
}

#[derive(Default)]
struct Tally {
    stations: u64,
    busy: u64,
    starved: BTreeMap<Res, u64>,
    blocked: BTreeMap<Res, u64>,
}

/// 一间厂房的记录。
#[derive(Default)]
pub(crate) struct Gauge {
    ticks: u64,
    groups: BTreeMap<GroupId, Tally>,
    found: Option<Bottleneck>,
}

impl Gauge {
    /// 最近一段记录的结论。
    pub fn found(&self) -> Option<&Bottleneck> {
        self.found.as_ref()
    }

    /// 记一刻。换了台位（增减、换型号）从头记，旧结论作废。
    pub fn record(&mut self, line: &Line, conditions: &Conditions) {
        if conditions.open.is_empty() {
            return;
        }
        let same = self.groups.len() == line.groups().count()
            && line.groups().all(|(id, g)| {
                let old = self.groups.get(id);
                old.is_some_and(|t| t.stations == g.devices())
            });
        if !same {
            *self = Gauge::default();
            for (id, group) in line.groups() {
                let tally = Tally {
                    stations: group.devices(),
                    ..Tally::default()
                };
                self.groups.insert(id.clone(), tally);
            }
        }
        for (id, group) in line.groups() {
            let Some(tally) = self.groups.get_mut(id) else {
                continue;
            };
            let busy = group.busy().min(tally.stations);
            tally.busy += busy;
            if let Some(res) = line.blocked(id) {
                *tally.blocked.entry(res).or_default() += 1;
            } else if busy < tally.stations {
                if let Some(&res) = line.wanting(id).first() {
                    *tally.starved.entry(res).or_default() += 1;
                }
            }
        }
        self.ticks += 1;
        if self.ticks >= WINDOW_TICKS {
            self.found = self.judge(line);
            self.ticks = 0;
            for tally in self.groups.values_mut() {
                tally.busy = 0;
                tally.starved.clear();
                tally.blocked.clear();
            }
        }
    }

    fn judge(&self, line: &Line) -> Option<Bottleneck> {
        let load = |t: &Tally| {
            (t.busy * 1000)
                .checked_div(t.stations * self.ticks)
                .unwrap_or(0)
        };
        let waiters = |id: &GroupId| {
            let Some(group) = line.group(id) else {
                return 0;
            };
            let made = group.nominal_outputs();
            let waits = |t: &Tally| {
                made.iter().any(|(res, _)| {
                    t.starved
                        .get(res)
                        .is_some_and(|&n| n * 1000 >= self.ticks * MOSTLY)
                })
            };
            self.groups.values().filter(|t| waits(t)).count()
        };
        let report = |id: &GroupId, cause| Bottleneck {
            model: id.model.clone(),
            cause,
            load: (load(&self.groups[id]) / 10).min(100) as u8,
            waiters: waiters(id),
        };
        // 满负荷的里面，先挑有人等的；都没人等时挑靠后的（吃厂内中间料的）。
        let inner = |id: &GroupId| {
            let inputs = line.group(id).into_iter().flat_map(|g| g.inputs());
            inputs.filter(|&(res, _)| line.makes(res)).count().min(1)
        };
        let full = self.groups.iter().filter(|(_, t)| load(t) >= FULL);
        if let Some((id, _)) = full.max_by_key(|(id, t)| (waiters(id), inner(id), load(t))) {
            return Some(report(id, Cause::Full));
        }
        let most = |of: fn(&Tally) -> &BTreeMap<Res, u64>, keep: &dyn Fn(Res) -> bool| {
            let each = self.groups.iter();
            let all = each.flat_map(|(id, t)| of(t).iter().map(move |(&res, &n)| (id, res, n)));
            all.filter(|&(_, res, n)| keep(res) && n * 1000 >= self.ticks * MOSTLY)
                .max_by_key(|&(_, _, n)| n)
                .map(|(id, res, _)| (id, res))
        };
        if let Some((id, res)) = most(|t| &t.blocked, &|res| !line.uses(res)) {
            return Some(report(id, Cause::Output(res)));
        }
        let (id, res) = most(|t| &t.starved, &|res| !line.makes(res))?;
        Some(report(id, Cause::Input(res)))
    }
}
