//! 全知模式的整段备料规划：从目标物品出发按配方图倒推，合并共享中间料、工位、工具与熔炼燃料。

use super::{GatherPlan, LeafNeed, PlanEnv};
use crate::fluid::is_fluid_way;
use crate::know::{How, Way};
use mw_world::{BlockId, ToolKind};
use std::collections::{BTreeMap, BTreeSet};

const FLUID_WEIGHT: f64 = 4.0;
const UNSEEN_PENALTY: f64 = 60.0;
const MAX_EXPANSIONS: usize = 128;
const MAX_LEAF_KINDS: usize = 16;
const MAX_TOTAL_LEAVES: u32 = 320;

struct Planner<'a> {
    env: &'a PlanEnv<'a>,
    available: BTreeMap<String, u32>,
    surplus: BTreeMap<String, u32>,
    pending: BTreeMap<String, u32>,
    deps: BTreeMap<String, BTreeSet<String>>,
    stations: BTreeSet<String>,
    tools: Vec<(ToolKind, u8)>,
    leaves: BTreeMap<String, LeafNeed>,
    pinned: BTreeMap<String, Way>,
    smelt_secs: f64,
}

impl<'a> Planner<'a> {
    fn new(env: &'a PlanEnv<'a>) -> Self {
        Self {
            env,
            available: BTreeMap::new(),
            surplus: BTreeMap::new(),
            pending: BTreeMap::new(),
            deps: BTreeMap::new(),
            stations: BTreeSet::new(),
            tools: Vec::new(),
            leaves: BTreeMap::new(),
            pinned: BTreeMap::new(),
            smelt_secs: 0.0,
        }
    }

    fn avail(&mut self, item: &str) -> u32 {
        *self
            .available
            .entry(item.to_owned())
            .or_insert_with(|| (self.env.avail)(item))
    }

    fn add_demand(&mut self, item: &str, mut n: u32) {
        if let Some(extra) = self.surplus.get_mut(item) {
            let take = n.min(*extra);
            *extra -= take;
            n -= take;
        }
        if n == 0 {
            return;
        }
        let avail = self.avail(item);
        let take = n.min(avail);
        if take > 0 {
            self.available.insert(item.to_owned(), avail - take);
            n -= take;
        }
        if n > 0 {
            *self.pending.entry(item.to_owned()).or_default() += n;
        }
    }

    fn reaches(&self, from: &str, target: &str, seen: &mut BTreeSet<String>) -> bool {
        if from == target {
            return true;
        }
        if !seen.insert(from.to_owned()) {
            return false;
        }
        self.deps
            .get(from)
            .is_some_and(|next| next.iter().any(|k| self.reaches(k, target, seen)))
    }

    fn add_dep(&mut self, from: &str, to: &str, qty: u32) {
        self.deps
            .entry(from.to_owned())
            .or_default()
            .insert(to.to_owned());
        self.add_demand(to, qty);
    }

    fn way_inputs(&self, w: &Way) -> Vec<(String, u32)> {
        let mut inputs = w.inputs.clone();
        if is_fluid_way(w) {
            inputs.retain(|(k, _)| self.env.items.id(k).is_some());
        }
        inputs
    }

    fn block_penalty(&self, block: BlockId) -> f64 {
        match (self.env.block_dist)(block) {
            Some(d) => f64::from(d.min(200.0)) * 0.2,
            None => UNSEEN_PENALTY,
        }
    }

    fn dig_penalty(&self, item: &str) -> f64 {
        let ways = self.env.book.ways(item);
        let mut best = f64::INFINITY;
        for w in ways {
            let How::Dig(b, _) = w.how else {
                return 0.0;
            };
            best = best.min(self.block_penalty(b));
        }
        if ways.is_empty() {
            0.0
        } else {
            best
        }
    }

    fn pick_way(&self, item: &str) -> Option<Way> {
        let avail_now = |k: &str| {
            self.available
                .get(k)
                .copied()
                .unwrap_or_else(|| (self.env.avail)(k))
                + self.surplus.get(k).copied().unwrap_or(0)
        };
        let acyclic = |k: &str| k == item || !self.reaches(k, item, &mut BTreeSet::new());
        let score = |w: &Way| {
            let short: f64 = self
                .way_inputs(w)
                .into_iter()
                .map(|(k, c)| {
                    let rem = c.saturating_sub(avail_now(&k));
                    (k, rem)
                })
                .filter(|(_, c)| *c > 0)
                .map(|(k, c)| f64::from(c) * self.env.book.cost(&k) + self.dig_penalty(&k))
                .sum();
            let station = match w.station() {
                Some(s) if !(self.env.has_station)(s) && avail_now(s) == 0 => self.env.book.cost(s),
                _ => 0.0,
            };
            let hunt = match w.how {
                How::Dig(b, _) => self.block_penalty(b),
                _ => 0.0,
            };
            let base = (short + w.secs) / f64::from(w.out.max(1)) + station + hunt;
            if is_fluid_way(w) {
                base * FLUID_WEIGHT
            } else {
                base
            }
        };
        self.env
            .book
            .ways(item)
            .iter()
            .filter(|w| self.env.book.way_cost(self.env.items, w).is_finite())
            .filter(|w| !matches!(w.how, How::Grove | How::Tap))
            .filter(|w| {
                self.way_inputs(w)
                    .iter()
                    .all(|(k, _)| k != item && acyclic(k))
            })
            .filter(|w| w.station().is_none_or(acyclic))
            .min_by(|a, b| score(a).total_cmp(&score(b)))
            .cloned()
    }

    fn drain_pending(&mut self, max_steps: usize) {
        for _ in 0..max_steps {
            let next = self
                .pending
                .iter()
                .filter(|(_, n)| **n > 0)
                .max_by(|a, b| {
                    self.env
                        .book
                        .cost(a.0)
                        .total_cmp(&self.env.book.cost(b.0))
                        .then_with(|| a.0.cmp(b.0))
                })
                .map(|(k, n)| (k.clone(), *n));
            let Some((item, need)) = next else { break };
            self.pending.remove(&item);
            if let Some(way) = self.pick_way(&item) {
                self.expand(&item, need, &way);
            }
        }
    }

    fn expand(&mut self, item: &str, need: u32, way: &Way) {
        if let How::Dig(block, req) = &way.how {
            let base = (self.env.avail)(item);
            let e = self.leaves.entry(item.to_owned()).or_insert(LeafNeed {
                item: item.to_owned(),
                block: *block,
                want: base,
                req: *req,
            });
            e.want = e.want.saturating_add(need);
            if let Some((k, t)) = req.filter(|(k, t)| (self.env.tool_tier)(*k).unwrap_or(0) < *t) {
                let fresh = !self.tools.contains(&(k, t));
                if fresh {
                    self.tools.push((k, t));
                }
                let best =
                    fresh.then(|| self.env.book.tools(self.env.items, k, t).into_iter().next());
                if let Some(Some(tool)) = best.filter(|b| {
                    b.as_deref()
                        .is_some_and(|x| x != item && !self.reaches(x, item, &mut BTreeSet::new()))
                }) {
                    self.add_dep(item, &tool, 1);
                }
            }
            return;
        }
        let out = way.out.max(1);
        let lots = need.div_ceil(out);
        let extra = lots.saturating_mul(out).saturating_sub(need);
        if extra > 0 {
            *self.surplus.entry(item.to_owned()).or_default() += extra;
        }
        if matches!(way.how, How::Smelt(_)) {
            self.smelt_secs += way.secs * f64::from(lots);
        }
        if let Some(s) = way.station().filter(|s| {
            !(self.env.has_station)(s)
                && self.env.book.cost(s).is_finite()
                && !self.reaches(s, item, &mut BTreeSet::new())
        }) {
            if self.stations.insert(s.to_owned()) {
                self.add_dep(item, s, 1);
            }
        }
        self.pinned.insert(item.to_owned(), way.clone());
        for (inp, c) in self.way_inputs(way) {
            self.add_dep(item, &inp, c.saturating_mul(lots));
        }
    }

    fn finish(mut self) -> GatherPlan {
        if self.smelt_secs > 0.0 && self.env.book.cost("coal").is_finite() {
            if let Some(burn) = (self.env.fuel_burn_secs)("coal").filter(|b| *b > 0.0) {
                let need_coal = (self.smelt_secs / burn).ceil().max(1.0) as u32;
                let coal_need = need_coal.saturating_sub((self.env.avail)("charcoal"));
                if coal_need > 0 {
                    self.add_demand("coal", coal_need);
                    self.drain_pending(16);
                }
            }
        }
        let mut total = 0u32;
        let mut leaves: Vec<LeafNeed> = self
            .leaves
            .into_values()
            .filter(|l| {
                let delta = l.want.saturating_sub((self.env.avail)(&l.item));
                let fits = delta > 0 && total.saturating_add(delta) <= MAX_TOTAL_LEAVES;
                total = if fits { total + delta } else { total };
                fits
            })
            .take(MAX_LEAF_KINDS)
            .collect();
        leaves.sort_by(|a, b| {
            let ord = |l: &LeafNeed| {
                (
                    l.req.map_or(0, |(_, t)| t),
                    u8::from(l.item.ends_with("_ore")),
                )
            };
            let dist = |b: BlockId| (self.env.block_dist)(b).unwrap_or(f32::INFINITY);
            ord(a)
                .cmp(&ord(b))
                .then_with(|| dist(a.block).total_cmp(&dist(b.block)))
                .then_with(|| a.item.cmp(&b.item))
        });
        GatherPlan {
            pinned: self.pinned,
            leaves,
            smelt_secs: self.smelt_secs,
            stations: self.stations,
        }
    }
}

/// 根据目标物品清单按配方图倒推整段备料计划。
pub fn plan_bundle(targets: &[(&str, u32)], env: &PlanEnv<'_>) -> GatherPlan {
    let mut planner = Planner::new(env);
    for &(item, n) in targets {
        planner.add_demand(item, n);
    }
    planner.drain_pending(MAX_EXPANSIONS);
    planner.finish()
}
