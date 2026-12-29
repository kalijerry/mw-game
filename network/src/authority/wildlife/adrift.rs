//! 联机：没人坐的船和矿车家族按 `mw-transport` 的规则自己动，和单机同一套。
//!
//! 有人坐着时由那位玩家的脚步带着走，在会动的甲板上归 `mw-passengers`，这里都不碰。
//! 本步末尾统一执行探测/激活铁轨、漏斗矿车穿块吸物与站台卸货、动力炉推动及炸药矿车引信。

use super::fall::is_rail;
use super::Wildlife;
use crate::authority::decks::Land;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_passengers::WorldView;
use mw_runtime::ActorPose;
use mw_sandbox::rail::{ACTIVATOR_BLOCK, BOOSTER_BLOCK, DETECTOR_BLOCK};
use mw_transport::{
    drift_boat, drift_cart_driven, is_cart_kind, rail_connections, switch_exit, wagon_at_mm,
    CartDrive, CartImpact, CellVec, Heading, Rail, RailView, Wagon, BOAT_KIND, CART_FURNACE_KIND,
};
use mw_world::sim_range::SimRange;
use mw_world::{BlockAccess, BlockPos, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

/// 没人坐的载具此刻的运动状态，按实体编号。停稳的不记；重开服务端后从静止算起。
#[derive(Default)]
pub(super) struct Adrift {
    /// 船的速度，格/秒。
    boats: BTreeMap<u64, [f32; 3]>,
    carts: BTreeMap<u64, Wagon>,
    /// 动力炉矿车向相邻空矿车施加的待执行推速（车编号 -> 最低推速）。
    pushed: BTreeMap<u64, f32>,
}

/// 地形里的铁轨（含加速轨通断电与信号道岔）。没载入的区块读不到。
struct Rails<'a> {
    land: Land<'a>,
    names: &'a [String],
    signals: &'a BTreeMap<[Coord; 3], (bool, bool)>,
}

impl RailView for Rails<'_> {
    fn rail(&self, c: CellVec) -> Option<Rail> {
        let id = self.land.block(BlockPos::new(c.x, c.y, c.z))?;
        let name = self.names.get(id.0 as usize)?;
        if name == BOOSTER_BLOCK {
            let &(wired, powered) = self
                .signals
                .get(&[c.x, c.y, c.z])
                .unwrap_or(&(false, false));
            // 未接任何信号元件时保持加速（兼容独立矿道）；接了信号元件则通电加速、断电急刹。
            return Some(if !wired || powered {
                Rail::Booster
            } else {
                Rail::BoosterOff
            });
        }
        if name == DETECTOR_BLOCK {
            return Some(Rail::Detector);
        }
        if name == ACTIVATOR_BLOCK {
            return Some(Rail::Activator);
        }
        is_rail(name).then_some(Rail::Plain)
    }

    fn switch_heading(&self, cell: CellVec, from: Heading) -> Option<Heading> {
        let &(wired, powered) = self.signals.get(&[cell.x, cell.y, cell.z])?;
        if !wired || rail_connections(self, cell).len() < 3 {
            return None;
        }
        switch_exit(self, cell, from, powered)
    }
}

impl AuthorityState {
    /// 每个固定步长一次。
    pub(super) fn step_adrift(&mut self) -> Result<()> {
        let sim = self.sim_range();
        let boats = self.wildlife.unridden(BOAT_KIND, sim.as_ref());
        let carts = self.wildlife.unridden_carts(sim.as_ref());
        self.wildlife.adrift.keep(&boats, &carts);
        let dt_ms = u64::from(self.world.tick_ms());
        let dt = dt_ms as f32 / 1_000.0;
        let mut impacts: Vec<(u64, CartImpact)> = Vec::new();
        if !boats.is_empty() || !carts.is_empty() {
            let signals = self.collect_rail_signals(&carts);
            let blocks = self.deck_blocks()?;
            let (_, terrain) = self
                .dim
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("terrain unavailable")?;
            let land = Land(terrain);
            let view = WorldView::new(&land, &*blocks);
            let rails = Rails {
                land: Land(terrain),
                names: &self.catalog.block_names,
                signals: &signals,
            };
            for (id, old) in boats {
                let known = &mut self.dim.wildlife.adrift.boats;
                let vel = known.remove(&id).unwrap_or_default();
                let (at, yaw) = (old.pos_mm, old.yaw_mdeg);
                let (pos_mm, vel) = drift_boat(&view, &self.motion.physics, at, yaw, vel, dt);
                known.extend(vel.map(|v| (id, v)));
                self.dim.wildlife.put(id, old, pos_mm, yaw);
            }
            for (id, kind, old) in carts {
                let mut drive = CartDrive::default();
                if kind == CART_FURNACE_KIND {
                    if let Some(rec) = self.dim.wildlife.carts.records.get_mut(&id) {
                        if rec.fuel_ms > 0 {
                            rec.fuel_ms = rec.fuel_ms.saturating_sub(dt_ms);
                            drive.throttle = 1.0;
                        }
                    }
                }
                let known = &mut self.dim.wildlife.adrift.carts;
                let mut was = known.remove(&id);
                let pushed = self.dim.wildlife.adrift.pushed.remove(&id);
                let at = (old.pos_mm, old.yaw_mdeg);
                if let Some(push_speed) = pushed {
                    let max_speed = mw_transport::CartParams::default().max_speed;
                    let mut wagon =
                        was.unwrap_or_else(|| wagon_at_mm(&rails, old.pos_mm, old.yaw_mdeg));
                    if wagon.speed() < push_speed {
                        wagon.set_speed(push_speed, max_speed);
                    }
                    was = Some(wagon);
                }
                let (pos_mm, yaw, now, impact) =
                    drift_cart_driven(&view, &rails, &self.motion.physics, at, was, drive, dt);
                known.extend(now.map(|c| (id, c)));
                self.dim.wildlife.put(id, old, pos_mm, yaw);
                if impact.fell_speed > 0.0 || impact.wall_speed > 0.0 {
                    impacts.push((id, impact));
                }
            }
        }
        self.step_rail_automation(&impacts, sim.as_ref())
    }

    fn collect_rail_signals(
        &self,
        carts: &[(u64, String, ActorPose)],
    ) -> BTreeMap<[Coord; 3], (bool, bool)> {
        let mut out = BTreeMap::new();
        for &(_, _, pose) in carts {
            let cell = pose.pos_mm.map(|v| v.div_euclid(1_000));
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let (Some(x), Some(y), Some(z)) = (
                            cell[0].checked_add(dx),
                            cell[1].checked_add(dy),
                            cell[2].checked_add(dz),
                        ) else {
                            continue;
                        };
                        let p = [x, y, z];
                        out.entry(p)
                            .or_insert_with(|| super::carts::has_signal_control(self, p));
                    }
                }
            }
        }
        out
    }
}

impl Adrift {
    /// 读取空矿车当前缓存的运动状态（供动力炉推动前车）。
    pub(super) fn cart_state(&self, id: u64) -> Option<Wagon> {
        self.carts.get(&id).copied()
    }

    /// 动力炉矿车推动前方相邻空矿车提速至至少 `speed`（静止车同样可起步）。
    pub(super) fn boost_cart(&mut self, id: u64, speed: f32, max_speed: f32) {
        let target = speed.clamp(0.0, max_speed);
        if let Some(wagon) = self.carts.get_mut(&id) {
            if wagon.speed() < target {
                wagon.set_speed(target, max_speed);
            }
        }
        let slot = self.pushed.entry(id).or_insert(0.0);
        *slot = (*slot).max(target);
    }

    /// 有人坐上去、被甲板带走或收走的，丢掉旧速度。
    fn keep(&mut self, boats: &[(u64, ActorPose)], carts: &[(u64, String, ActorPose)]) {
        let boats: BTreeSet<_> = boats.iter().map(|(id, _)| *id).collect();
        let carts: BTreeSet<_> = carts.iter().map(|(id, _, _)| *id).collect();
        self.boats.retain(|id, _| boats.contains(id));
        self.carts.retain(|id, _| carts.contains(id));
        self.pushed.retain(|id, _| carts.contains(id));
    }
}

impl Wildlife {
    fn unridden(&self, kind: &str, sim: Option<&SimRange>) -> Vec<(u64, ActorPose)> {
        let names = self.actors.names();
        let active = self.actors.book().active();
        active
            .filter(|r| names.name(r.kind) == Some(kind))
            .filter(|r| !self.ridden(r.id) && !self.carried(r.id))
            .filter(|r| {
                let c = r.pose.chunk();
                sim.is_none_or(|s| s.contains(ChunkPos::new(c.x, c.y, c.z)))
            })
            .map(|r| (r.id, r.pose))
            .collect()
    }

    fn unridden_carts(&self, sim: Option<&SimRange>) -> Vec<(u64, String, ActorPose)> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .filter_map(|r| {
                let kind = names.name(r.kind)?;
                if !is_cart_kind(kind) || self.ridden(r.id) || self.carried(r.id) {
                    return None;
                }
                let c = r.pose.chunk();
                if sim.is_some_and(|s| !s.contains(ChunkPos::new(c.x, c.y, c.z))) {
                    return None;
                }
                Some((r.id, kind.to_owned(), r.pose))
            })
            .collect()
    }

    /// 挪到新位置。速度只记在内存里：台账会按水平速度再推一遍。
    fn put(&mut self, id: u64, old: ActorPose, pos_mm: [Coord; 3], yaw_mdeg: i32) {
        let pose = ActorPose {
            pos_mm,
            vel_mm_s: [0; 3],
            yaw_mdeg,
        };
        if pose != old {
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
