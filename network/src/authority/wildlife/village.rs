//! 服务端的村庄：村民记录、每人一份工分、走远的村民往回走。
//! 规则在 `mw-village`，物品收付在 `exec_village`；这里只管状态与存档。

use super::{ActorOp, ActorsRead, Wildlife};
use anyhow::{anyhow, Context, Result};
use mw_behavior::Cell;
use mw_runtime::{ActorDelta, ActorPose, ActorSpec, Residency, StateStore};
use mw_village::{
    walk_villager, VillageState, Walker, VILLAGER_HALF_WIDTH_MM, VILLAGER_HEIGHT_MM, VILLAGER_KIND,
    VILLAGER_SPEED_MM_S,
};
use mw_world::{ChunkPos, Coord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod raid_reward;

/// 存档域，也是日志里的域名。
pub(in crate::authority) const DOMAIN: &str = "authority-village";

pub(super) const VILLAGER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: VILLAGER_HALF_WIDTH_MM,
    height_mm: VILLAGER_HEIGHT_MM,
    speed_mm_s: VILLAGER_SPEED_MM_S as i32,
    residency: Residency::Persistent,
};

#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::authority) struct Village {
    /// 每次变更加一，日志重放按它判断一条记录是否已经包含。
    pub(in crate::authority) rev: u64,
    pub(in crate::authority) state: VillageState,
    /// 各玩家的工分。`state.coins` 平时为零，询价和落账时临时换入。
    pub(in crate::authority) purses: BTreeMap<u64, u64>,
    /// 各玩家的村落英雄限时折扣。`state.hero` 平时为 `None`，同步和询价时临时换入。
    #[serde(default)]
    pub(in crate::authority) heroes: BTreeMap<u64, mw_village::HeroBuff>,
    /// 主维度已结算的最后一个胜利序号，从 1 开始连续递增。
    #[serde(default)]
    settled_hero_victory: u64,
    /// 下一次查附近小村的游戏时刻。
    #[serde(skip)]
    pub(in crate::authority) checked_ms: u64,
}

impl Village {
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        match store.read_state(DOMAIN)? {
            Some(bytes) => Self::decode(&bytes),
            None => Ok(Self::default()),
        }
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.rev > 0 || !self.state.is_empty() || !self.heroes.is_empty() {
            store.write_state(DOMAIN, &self.encode())?;
        }
        Ok(())
    }

    pub(in crate::authority) fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("只含字符串键与整数")
    }

    pub(in crate::authority) fn decode(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))
    }

    /// 这名玩家看到的村庄：工分与村落英雄折扣换成他自己的。
    pub(in crate::authority) fn seen_by(&self, player: u64) -> VillageState {
        let mut state = self.state.clone();
        state.coins = self.purses.get(&player).copied().unwrap_or(0);
        state.hero = self.heroes.get(&player).copied();
        state
    }
}

impl Wildlife {
    /// 在 `pos_mm` 生成一位村民，返回生物编号。
    pub(in crate::authority) fn spawn_villager(&mut self, pos_mm: [Coord; 3]) -> Result<u64> {
        self.spawn_persistent(VILLAGER_KIND, pos_mm)
    }

    /// 在 `pos_mm` 生成常驻实体（村民、流浪商人或饰毯驮兽）。
    pub(in crate::authority) fn spawn_persistent(
        &mut self,
        kind: &str,
        pos_mm: [Coord; 3],
    ) -> Result<u64> {
        let op = ActorOp::SpawnWith {
            kind: kind.to_owned(),
            pos_mm,
            residency: Residency::Persistent,
        };
        let id = self
            .run_actor_op(op)
            .into_iter()
            .find_map(|d| match d {
                ActorDelta::Spawned(rec) => Some(rec.id),
                _ => None,
            })
            .context("spawn refused")?;
        self.run_actor_op(ActorOp::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        });
        Ok(id)
    }

    /// 活动中的村民或流浪商人的位姿。
    pub(in crate::authority) fn villager_pose(&self, id: u64) -> Option<ActorPose> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .find(|r| {
                r.id == id
                    && matches!(
                        names.name(r.kind),
                        Some(VILLAGER_KIND | mw_village::WANDERING_TRADER_KIND)
                    )
            })
            .map(|r| r.pose)
    }

    /// 按固定步长推进模拟范围内的村民：与单机共用 `mw_village::walk_villager`。
    pub(super) fn tend_villagers(
        &mut self,
        cells: &dyn Fn([Coord; 3]) -> Option<Cell>,
        dt_ms: u64,
        sim: Option<&mw_world::sim_range::SimRange>,
    ) {
        let now = self.actors.clock_ms();
        let seed = self.actors.seed();
        let names = self.actors.names();
        let moves: Vec<(u64, u64, ActorPose, ActorPose)> = self
            .actors
            .book()
            .active()
            .filter(|r| names.name(r.kind) == Some(VILLAGER_KIND))
            .filter(|r| !self.ridden(r.id) && !self.carried(r.id))
            .filter(|r| {
                let c = r.pose.chunk();
                sim.is_none_or(|range| range.contains(ChunkPos::new(c.x, c.y, c.z)))
            })
            .filter_map(|r| {
                let home = self.village.state.member(r.id)?.home;
                let who = Walker { seed, id: r.id };
                let (pos_mm, yaw_mdeg) =
                    walk_villager(who, home, now, dt_ms, r.pose.pos_mm, r.pose.yaw_mdeg, cells);
                let next = ActorPose {
                    pos_mm,
                    vel_mm_s: [0, r.pose.vel_mm_s[1], 0],
                    yaw_mdeg,
                };
                Some((r.id, r.next_turn_ms, r.pose, next))
            })
            .collect();
        let mut ops = Vec::with_capacity(moves.len());
        for (id, next_turn_ms, was, pose) in moves {
            if next_turn_ms != u64::MAX {
                ops.push(ActorOp::SetNextTurn {
                    id,
                    next_turn_ms: u64::MAX,
                });
            }
            if was != pose {
                ops.push(ActorOp::SetPose { id, pose });
            }
        }
        if !ops.is_empty() {
            self.run_actor_ops(ops);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::wildlife::{Wildlife, WildlifeLimits};
    use mw_runtime::MemoryStore;
    use mw_village::{VILLAGER_ROAM_MM, VILLAGER_STEP_MS};
    use std::collections::BTreeSet;

    const SOLID: Cell = Cell::whole(true, false);
    const WATER: Cell = Cell::whole(false, true);
    const AIR: Cell = Cell::whole(false, false);

    fn open_wildlife(seed: i64) -> Wildlife {
        let loaded = BTreeSet::from([ChunkPos::new(0, 0, 0)]);
        Wildlife::open(
            &mut MemoryStore::default(),
            seed,
            0,
            &loaded,
            WildlifeLimits::default(),
        )
        .unwrap()
    }

    #[test]
    fn server_villager_detours_wall_avoids_deep_water_and_matches_shared_rule() {
        let seed = 42_i64;
        let mut w = open_wildlife(seed);
        let id = w.spawn_villager([1_500, 5_000, 5_500]).unwrap();
        let home = [8, 5, 5];
        w.village.state.settle(id, home);

        // 墙在 x = 4, z = 2..=8；南侧 z = 9..=12 是深水（只剩北侧干路）。
        let cells = |p: [Coord; 3]| {
            if p[0] == 4 && (2..=8).contains(&p[2]) && (5..=6).contains(&p[1]) {
                return Some(SOLID);
            }
            if (9..=12).contains(&p[2]) && (1..=4).contains(&p[1]) {
                return Some(WATER);
            }
            Some(if p[1] < 5 { SOLID } else { AIR })
        };

        let mut ref_pos = [1_500, 5_000, 5_500];
        let mut ref_yaw = 0;
        let mut reached = false;
        for step in 1..=700 {
            let now = step * VILLAGER_STEP_MS;
            w.run_actor_op(ActorOp::Advance {
                until_ms: now,
                loaded_regions: vec![super::super::streams::runtime_chunk(ChunkPos::new(0, 0, 0))],
                sim_regions: None,
            });
            w.tend_villagers(&cells, VILLAGER_STEP_MS, None);
            let pose = w.villager_pose(id).unwrap();
            (ref_pos, ref_yaw) = walk_villager(
                Walker {
                    seed: seed as u64,
                    id,
                },
                home,
                now,
                VILLAGER_STEP_MS,
                ref_pos,
                ref_yaw,
                &cells,
            );
            assert_eq!(
                pose.pos_mm, ref_pos,
                "第 {step} 步服务端位置与共用规则不一致"
            );
            assert_eq!(
                pose.yaw_mdeg, ref_yaw,
                "第 {step} 步服务端朝向与共用规则不一致"
            );
            assert!(
                !mw_behavior::wet(&cells, pose.pos_mm),
                "第 {step} 步走进深水：{pose:?}"
            );
            let dx = (pose.pos_mm[0] - (home[0] * 1_000 + 500)) as f64;
            let dz = (pose.pos_mm[2] - (home[2] * 1_000 + 500)) as f64;
            if dx.hypot(dz) <= VILLAGER_ROAM_MM as f64 {
                reached = true;
                break;
            }
        }
        assert!(reached, "服务端村民没能绕墙并避开深水回到落脚点");
    }
}
