//! 多人睡觉：逐个记下已经躺下的玩家，同维度在线的人都躺下才跳夜。
//!
//! 客户端没有“睡眠中”状态，服务端按结果判定：用过床之后仍在原地、床还在、没有掉血，
//! 就算还在睡；走开、床被拆、受伤或离线即醒。记录只在内存里，重启后重新躺下即可。

use super::state::AuthorityState;
use mw_coord::Coord;
use mw_session::PlayerId;
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeSet;

/// 离开躺下位置超过这么远（米）算起身。
const WAKE_DISTANCE: f64 = 1.5;

/// 一名已躺下玩家的快照。
#[derive(Clone, Copy)]
pub(super) struct Sleeper {
    bed: [Coord; 3],
    feet: Option<[f64; 3]>,
    health: u32,
}

fn format_sleep_notice(asleep: usize, total: usize) -> String {
    format!("已入睡 {asleep}/{total} 名玩家，全部入睡后跳过黑夜")
}

fn format_wake_notice(asleep: usize, total: usize) -> String {
    format!("已起身，当前 {asleep}/{total} 名玩家已入睡")
}

impl AuthorityState {
    fn health_of(&self, player: PlayerId) -> u32 {
        self.life.vitals.rec(player.0).map_or(0, |r| r.health())
    }

    fn still_asleep(&self, player: PlayerId) -> bool {
        let Some(s) = self.life.sleepers.get(&player) else {
            return false;
        };
        let moved = match (s.feet, self.player_feet(player)) {
            (Some(a), Some(b)) => {
                (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() > WAKE_DISTANCE.powi(2)
            }
            _ => false,
        };
        !moved && self.health_of(player) >= s.health && super::exec_respawn::bed_stands(self, s.bed)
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

    /// `player` 现在躺下后，是否满足 `playersSleepingPercentage` 阈值可跳过黑夜。
    pub(super) fn all_asleep_with(&self, player: PlayerId) -> bool {
        let dim = self.route.dims.current(player).dim;
        let peers: Vec<PlayerId> = self
            .online_players()
            .into_iter()
            .map(PlayerId)
            .filter(|&p| self.route.dims.current(p).dim == dim)
            .collect();
        let total = peers.len().max(1);
        let asleep = peers
            .into_iter()
            .filter(|&p| p == player || self.still_asleep(p))
            .count();
        asleep >= self.server.srv_world.gamerules.required_sleepers(total)
    }

    /// 睡觉命令通过后记下这名玩家；白天用床只绑定重生点，不算躺下。跳夜后全体起身。
    pub(super) fn note_sleep(&mut self, player: PlayerId, bed: [Coord; 3], skipped: bool) {
        let dim = self.route.dims.current(player).dim;
        if skipped {
            self.life.sleepers.clear();
            // 跳夜时最后一名玩家也要收到人数，单人直接看到 1/1。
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
            };
            self.life.sleepers.insert(player, sleeper);
            if !was_asleep {
                let (peers, asleep, total) = self.sleep_progress_in_dim(&dim);
                let msg = format_sleep_notice(asleep, total);
                self.broadcast_sleep_notice(&peers, &msg);
            }
        }
    }

    /// 天亮后旧的躺下记录作废；入夜期间检测到玩家起身时向同维玩家播报最新进度（幂等不刷屏）。
    pub(super) fn wake_at_day(&mut self) {
        if self.life.sleepers.is_empty() {
            return;
        }
        if !self.wildlife.is_night() {
            self.life.sleepers.clear();
            return;
        }
        let online = self.online_players();
        let woken: Vec<PlayerId> = self
            .life
            .sleepers
            .keys()
            .copied()
            .filter(|p| !online.contains(&p.0) || !self.still_asleep(*p))
            .collect();
        if woken.is_empty() {
            return;
        }
        let mut dims = BTreeSet::new();
        for p in woken {
            self.life.sleepers.remove(&p);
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
mod tests {
    use super::{format_sleep_notice, format_wake_notice, Sleeper};
    use crate::authority::state::AuthorityState;
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_session::PlayerId;
    use mw_world::NameTable;
    use std::collections::BTreeMap;
    use std::sync::{Arc, RwLock};

    #[test]
    fn sleep_and_wake_messages_include_counts() {
        assert_eq!(
            format_sleep_notice(1, 3),
            "已入睡 1/3 名玩家，全部入睡后跳过黑夜"
        );
        assert_eq!(format_wake_notice(0, 2), "已起身，当前 0/2 名玩家已入睡");
    }

    fn test_state() -> AuthorityState {
        let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
        let empty = Arc::new(NameTable::from_names(Vec::new()));
        AuthorityState::for_test(
            world,
            empty.clone(),
            empty,
            Arc::new(RwLock::new(BTreeMap::new())),
            BTreeMap::new(),
        )
    }

    #[test]
    fn solo_skip_reports_full_count_once_to_the_sleeper() {
        let mut st = test_state();
        let p = PlayerId(1);
        st.note_sleep(p, [0, 64, 0], true);
        st.wake_at_day();
        let batch = st.online.chat.poll_since(p, 0, 4);
        assert_eq!(batch.messages.len(), 1);
        assert_eq!(batch.messages[0].text, "已入睡 1/1 名玩家，黑夜已跳过");
        assert!(!st.online.chat.has_since(PlayerId(2), 0));
    }

    #[test]
    fn wake_at_day_removes_stale_sleeper_once_and_does_not_spam() {
        let mut st = test_state();
        let p = PlayerId(1);
        st.life.sleepers.insert(
            p,
            Sleeper {
                bed: [0, 64, 0],
                feet: Some([0.0, 64.0, 0.0]),
                health: 20,
            },
        );
        st.wake_at_day();
        assert!(st.life.sleepers.is_empty());
        // 第二次调用应为空操作，不重复播报。
        st.wake_at_day();
        assert!(st.life.sleepers.is_empty());
    }
}
