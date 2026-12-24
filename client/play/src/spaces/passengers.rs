//! 单机：生物和没人开的小船、坐骑、脱轨矿车踏上会动的空间以后由 `mw-passengers` 推进。
//!
//! 台账里照旧记主世界的位置和速度，画面改按它在甲板上的位置画，车身怎么晃都贴着脚下。

use super::SpaceHost;
use crate::game::VoxelGame;
use glam::{DQuat, DVec3, EulerRot};
use mw_fleet::RiderView;
use mw_motion::Time;
use mw_passengers::rideable_on_deck;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_space::{Grid, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::ring_shape_of;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

mod ride;
mod walkers;

/// 联机时服务端说的：谁站在哪个空间的哪里。收到一份挪一次，两份之间画面慢慢跟上。
#[derive(Default)]
pub(super) struct Told(BTreeMap<u64, Standing>);

struct Standing {
    space: SpaceKey,
    at: DVec3,
    to: DVec3,
    yaw: f64,
    to_yaw: f64,
}

/// 每秒跟上多少倍的差距。
const CATCH: f64 = 15.0;
/// 差这么远就直接摆过去，格。
const HOP: f64 = 2.0;

impl Told {
    pub(super) fn take(&mut self, riders: &[RiderView]) {
        let mut old = std::mem::take(&mut self.0);
        for r in riders {
            let (space, to) = (SpaceKey(r.space), DVec3::from(r.at.map(f64::from)));
            let to_yaw = (f64::from(r.yaw_mdeg) / 1_000.0).to_radians();
            let was = old.remove(&r.id);
            let was = was.filter(|s| s.space == space && s.at.distance(to) < HOP);
            let (at, yaw) = was.map_or((to, to_yaw), |s| (s.at, s.yaw));
            let now = Standing {
                space,
                at,
                to,
                yaw,
                to_yaw,
            };
            self.0.insert(r.id, now);
        }
    }

    pub(super) fn follow(&mut self, dt: f32) {
        let k = 1.0 - (-CATCH * f64::from(dt.max(0.0))).exp();
        for s in self.0.values_mut() {
            s.at += (s.to - s.at) * k;
            let turn = (s.to_yaw - s.yaw + PI).rem_euclid(TAU) - PI;
            s.yaw += turn * k;
        }
    }
}

impl SpaceHost {
    /// 画面上这个空间此刻的样子。
    fn seen(&self, key: SpaceKey, now_ms: u64) -> Option<Placed> {
        if let Some(&id) = self.ids.get(&key) {
            let now = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
            return Some(Placed {
                grid: Grid::Ring(ring_shape_of(self.spaces.get(key)?)),
                pose: self.rig.pose(id, now)?,
            });
        }
        Some(Placed {
            grid: Grid::Straight,
            pose: self.yard.as_ref()?.fleet.shown(key)?,
        })
    }
}
