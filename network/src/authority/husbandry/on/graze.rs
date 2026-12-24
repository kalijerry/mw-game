//! 联机牲畜的自主行为：闲逛、受惊逃跑、跟着手里的饲料走。规则与单机同在 `mw_behavior`。

use crate::authority::wildlife::Wildlife;
use mw_behavior::{graze, sense, Cell, Scare, Wanderer};
use mw_mod_husbandry::host::{shy_reach, walker};
use mw_world::Coord;

/// 这一步的读数：谁拿着饲料、现在几点、走多长。
pub(in crate::authority) struct Round<'a> {
    pub lures: &'a [[Coord; 3]],
    /// 在场的全部玩家脚位，怕人的动物躲着他们。
    pub people: &'a [[Coord; 3]],
    pub now_ms: u64,
    pub dt_ms: u64,
    pub sim: Option<&'a mw_world::sim_range::SimRange>,
}

impl super::HusbandryServer {
    /// 在脚位 `at` 出了事，附近的牲畜受惊。
    pub(in crate::authority) fn startle(&mut self, at: [Coord; 3], now_ms: u64) {
        self.scares.push(Scare::new(at, now_ms));
    }

    /// 走一步。`cells` 把畜栏围栏报成不许踩的方块。
    pub(in crate::authority) fn graze(
        &mut self,
        wildlife: &mut Wildlife,
        cells: &dyn Fn([Coord; 3]) -> Option<Cell>,
        round: Round<'_>,
    ) {
        self.scares.retain(|s| !s.over(round.now_ms));
        let seed = self.land.seed;
        wildlife.drive(|id, kind, pos_mm, yaw_mdeg| {
            let chunk = pos_mm.map(|v| v.div_euclid(16_000));
            if round.sim.is_some_and(|range| !range.contains_arr(chunk)) {
                return None;
            }
            let (half_width_mm, speed_mm_s) = walker(kind)?;
            let who = Wanderer {
                seed,
                id,
                speed_mm_s,
                half_width_mm,
            };
            let mut senses = sense(pos_mm, round.now_ms, &self.scares, round.lures);
            if let Some(reach) = shy_reach(kind) {
                senses = senses.shy(pos_mm, round.people, reach, round.now_ms);
            }
            Some(graze(
                who,
                senses,
                round.now_ms,
                round.dt_ms,
                pos_mm,
                yaw_mdeg,
                cells,
            ))
        });
    }
}
