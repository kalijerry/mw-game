//! 多人睡觉：逐个记下已躺下的玩家，按 `playersSleepingPercentage` 门槛判定是否跳过黑夜。
//!
//! 客户端没有“睡眠中”状态，服务端按结果判定：用过床之后仍在原地、床还在、没有掉血，
//! 就算还在睡；走开、床被拆、受伤或离线即醒。记录只在内存里，重启后重新躺下即可。
//! 一次性草席床（`base:straw_bed`）跳过黑夜后会被销毁且不覆盖个人重生点；非主世界误用爆裂。

use super::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use mw_coord::Coord;
use mw_sandbox::bed::STRAW_BED;
use mw_session::PlayerId;
use mw_world::BlockId;
use mw_worldgen::dimension::DimensionId;
use std::collections::{BTreeMap, BTreeSet};

/// 离开躺下位置超过这么远（米）算起身。
const WAKE_DISTANCE: f64 = 1.5;

/// 一名已躺下玩家的快照。
#[derive(Clone, Copy)]
pub(super) struct Sleeper {
    bed: [Coord; 3],
    feet: Option<[f64; 3]>,
    health: u32,
    straw: bool,
}

/// 联机睡眠状态与跳夜比例规则（`playersSleepingPercentage`，默认 100）。
pub(in crate::authority) struct SleepHost {
    players: BTreeMap<PlayerId, Sleeper>,
    /// 跳夜所需同维在线玩家百分比：`0` 为 1 人即可，`1..=100` 向上取整，`>100` 为禁止跳夜。
    pub(in crate::authority) percentage: u32,
}

impl Default for SleepHost {
    fn default() -> Self {
        Self {
            players: BTreeMap::new(),
            percentage: 100,
        }
    }
}

/// 按总在线人数 `total` 与 `playersSleepingPercentage` 计算跳夜所需入睡人数。
/// 返回 `None` 表示当前人数或规则不允许跳夜（例如 `pct > 100`）。
pub(in crate::authority) fn required_sleepers(total: usize, pct: u32) -> Option<usize> {
    if total == 0 || pct > 100 {
        return None;
    }
    if pct == 0 {
        return Some(1);
    }
    let need = (total as u64).saturating_mul(u64::from(pct)).div_ceil(100) as usize;
    Some(need.max(1).min(total))
}

fn format_sleep_notice(asleep: usize, need: usize, total: usize) -> String {
    if need == total {
        format!("已入睡 {asleep}/{total} 名玩家，全部入睡后跳过黑夜")
    } else {
        format!("已入睡 {asleep}/{need} 名玩家（在线 {total}），达到比例后跳过黑夜")
    }
}

fn format_wake_notice(asleep: usize, total: usize) -> String {
    format!("已起身，当前 {asleep}/{total} 名玩家已入睡")
}

impl AuthorityState {
    /// 设置 `playersSleepingPercentage`（预留供未来规则命令接线）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn set_players_sleeping_percentage(&mut self, pct: u32) {
        self.life.sleepers.percentage = pct;
    }

    /// 查询当前 `playersSleepingPercentage`。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn players_sleeping_percentage(&self) -> u32 {
        self.life.sleepers.percentage
    }

    fn health_of(&self, player: PlayerId) -> u32 {
        self.life.vitals.rec(player.0).map_or(0, |r| r.health())
    }

    fn still_asleep(&self, player: PlayerId) -> bool {
        let Some(s) = self.life.sleepers.players.get(&player) else {
            return false;
        };
        let moved = match (s.feet, self.player_feet(player)) {
            (Some(a), Some(b)) => {
                (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() > WAKE_DISTANCE.powi(2)
            }
            _ => false,
        };
        let bed_ok = if s.straw {
            super::exec_respawn::bed_or_straw_stands(self, s.bed)
        } else {
            super::exec_respawn::bed_stands(self, s.bed)
        };
        !moved && self.health_of(player) >= s.health && bed_ok
    }

    fn dim_online_players(&self, dim: &DimensionId) -> Vec<PlayerId> {
        self.online_players()
            .into_iter()
            .map(PlayerId)
            .filter(|&p| &self.route.dims.current(p).dim == dim)
            .collect()
    }

    fn sleep_progress_in_dim(&self, dim: &DimensionId) -> (Vec<PlayerId>, usize, usize) {
        let peers = self.dim_online_players(dim);
        let asleep = peers.iter().filter(|&&p| self.still_asleep(p)).count();
        let total = peers.len();
        (peers, asleep, total)
    }

    fn broadcast_sleep_notice(&mut self, peers: &[PlayerId], msg: &str) {
        for &p in peers {
            if let Err(e) = self.online.chat.tell(p, msg.into()) {
                eprintln!("mw-network: sleep progress notice skipped: {e:#}");
            }
        }
    }

    /// `player` 现在躺下后，是否满足当前维度的 `playersSleepingPercentage` 跳夜门槛。
    pub(super) fn all_asleep_with(&self, player: PlayerId) -> bool {
        let dim = self.route.dims.current(player).dim;
        let mut peers = self.dim_online_players(&dim);
        if !peers.contains(&player) {
            peers.push(player);
        }
        let Some(need) = required_sleepers(peers.len(), self.life.sleepers.percentage) else {
            return false;
        };
        let asleep = peers
            .iter()
            .filter(|&&p| p == player || self.still_asleep(p))
            .count();
        asleep >= need
    }

    /// 销毁本次参与跳夜的草席床（包含当前触发跳夜者与同维已入睡者）。
    fn consume_straw_beds(&mut self, dim: &DimensionId, trigger: (PlayerId, [Coord; 3], bool)) {
        let mut to_clear: Vec<[Coord; 3]> = self
            .life
            .sleepers
            .players
            .iter()
            .filter(|(p, s)| s.straw && &self.route.dims.current(**p).dim == dim)
            .map(|(_, s)| s.bed)
            .collect();
        if trigger.2 && !to_clear.contains(&trigger.1) {
            to_clear.push(trigger.1);
        }
        if to_clear.is_empty() {
            return;
        }
        let edits: Vec<_> = to_clear.into_iter().map(|p| (p, BlockId(0))).collect();
        let _ = self.in_dim(dim, |st| st.land_bulk(&group(&edits)));
        let _ = self.online.chat.tell(
            trigger.0,
            "草席床陪你熬过了一夜，已化作散草（重生点不变）".into(),
        );
    }

    /// 睡觉命令通过后记下这名玩家；白天用床只绑定重生点，不算躺下。跳夜后全体起身并销毁草席床。
    pub(super) fn note_sleep(&mut self, player: PlayerId, bed: [Coord; 3], skipped: bool) {
        let dim = self.route.dims.current(player).dim;
        let straw = self.block_name_at(bed).as_deref() == Some(STRAW_BED);
        if skipped {
            self.consume_straw_beds(&dim, (player, bed, straw));
            self.life.sleepers.players.clear();
            let mut peers = self.dim_online_players(&dim);
            if !peers.contains(&player) {
                peers.push(player);
            }
            let total = peers.len();
            let msg = format!("已入睡 {total}/{total} 名玩家，黑夜已跳过");
            self.broadcast_sleep_notice(&peers, &msg);
        } else if self.wildlife.is_night() {
            let was_asleep = self.still_asleep(player);
            let sleeper = Sleeper {
                bed,
                feet: self.player_feet(player),
                health: self.health_of(player),
                straw,
            };
            self.life.sleepers.players.insert(player, sleeper);
            if !was_asleep {
                let (peers, asleep, total) = self.sleep_progress_in_dim(&dim);
                let need = required_sleepers(total, self.life.sleepers.percentage).unwrap_or(total);
                let msg = format_sleep_notice(asleep, need, total);
                self.broadcast_sleep_notice(&peers, &msg);
            }
        }
    }

    fn block_name_at(&self, at: [Coord; 3]) -> Option<String> {
        let snap = self.terrain_snapshot().ok()?;
        super::hand_use::campfire::block_at(snap, at)
            .and_then(|b| self.catalog.block_names.get(b.0 as usize).cloned())
    }

    /// 天亮后旧的躺下记录作废；入夜期间检测到玩家起身时向同维玩家播报最新进度（幂等不刷屏）。
    /// 同时清理已移动离开坐垫的玩家坐姿记录。
    pub(super) fn wake_at_day(&mut self) {
        self.clear_stale_seats();
        if self.life.sleepers.players.is_empty() {
            return;
        }
        if !self.wildlife.is_night() {
            self.life.sleepers.players.clear();
            return;
        }
        let online = self.online_players();
        let woken: Vec<PlayerId> = self
            .life
            .sleepers
            .players
            .keys()
            .copied()
            .filter(|p| !online.contains(&p.0) || !self.still_asleep(*p))
            .collect();
        if woken.is_empty() {
            return;
        }
        let mut dims = BTreeSet::new();
        for p in woken {
            self.life.sleepers.players.remove(&p);
            dims.insert(self.route.dims.current(p).dim);
        }
        for dim in dims {
            let (peers, asleep, total) = self.sleep_progress_in_dim(&dim);
            if !peers.is_empty() {
                let msg = format_wake_notice(asleep, total);
                self.broadcast_sleep_notice(&peers, &msg);
            }
        }
    }
}

#[cfg(test)]
mod tests;
