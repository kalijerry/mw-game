//! 联机牲畜的自主行为：闲逛、受惊逃跑、跟着手里的饲料走，并按降频调度补足下落/浮水。规则与单机同在 `mw_behavior`。

use crate::authority::wildlife::Wildlife;
use mw_behavior::{fall, float, graze, sense, Cell, Scare, Wanderer};
use mw_mod_husbandry::host::{float_draft_mm, shy_reach, walker};
use mw_world::Coord;

/// 这一步的读数：谁拿着饲料、当前时间区间 `[from_ms, now_ms]`。
pub(in crate::authority) struct Round<'a> {
    pub lures: &'a [[Coord; 3]],
    /// 在场的全部玩家脚位，怕人的动物躲着他们。
    pub people: &'a [[Coord; 3]],
    pub from_ms: u64,
    pub now_ms: u64,
    #[allow(dead_code)]
    pub dt_ms: u64,
    pub sim: Option<&'a mw_world::sim_range::SimRange>,
}

impl super::HusbandryServer {
    /// 在脚位 `at` 出了事，附近的牲畜受惊。
    pub(in crate::authority) fn startle(&mut self, at: [Coord; 3], now_ms: u64) {
        self.scares.push(Scare::new(at, now_ms));
    }

    /// 走一步。`fenced` 把畜栏围栏报成不许踩的方块，`cells` 用于结算重力与浮力。
    pub(in crate::authority) fn graze(
        &mut self,
        wildlife: &mut Wildlife,
        fenced: &dyn Fn([Coord; 3]) -> Option<Cell>,
        cells: &dyn Fn([Coord; 3]) -> Option<Cell>,
        round: Round<'_>,
    ) {
        let seed = self.land.seed;
        wildlife.drive_cadenced(
            round.from_ms,
            round.now_ms,
            round.people,
            round.sim,
            |kind| walker(kind).is_some(),
            |id, kind, step_t, step_dt, pos_mm, yaw_mdeg, vy| {
                let (half_width_mm, speed_mm_s) = walker(kind).expect("managed kind");
                let who = Wanderer {
                    seed,
                    id,
                    speed_mm_s,
                    half_width_mm,
                };
                let mut senses = sense(pos_mm, step_t, &self.scares, round.lures);
                if let Some(reach) = shy_reach(kind) {
                    senses = senses.shy(pos_mm, round.people, reach, step_t);
                }
                let (walked, next_yaw) =
                    graze(who, senses, step_t, step_dt, pos_mm, yaw_mdeg, fenced);
                let (landed, next_vy) = match float_draft_mm(kind) {
                    Some(d) => float(cells, walked, vy, step_dt, d),
                    None => fall(cells, walked, vy, step_dt),
                };
                (landed, next_yaw, next_vy)
            },
        );
        self.scares.retain(|s| !s.over(round.now_ms));
    }
}
