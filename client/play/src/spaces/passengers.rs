//! 单机：生物和没人开的小船、坐骑、脱轨矿车踏上会动的空间以后由 `mw-passengers` 推进。
//!
//! 台账里照旧记主世界的位置和速度，画面改按它在甲板上的位置画，车身怎么晃都贴着脚下。

use super::SpaceHost;
use crate::game::VoxelGame;
use crate::vehicles::motion::Rails;
use glam::{DQuat, DVec3, EulerRot};
use mw_fleet::RiderView;
use mw_motion::{Pose, Time};
use mw_passengers::{
    deck_view, rideable_on_deck, steps_between, Deck, Place, Stage, Walker, WorldView, REST_MS,
};
use mw_runtime::local::Interval;
use mw_runtime::{ActorPose, ActorRecord};
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_space::{Grid, Placed};
use mw_space_store::{Space, SpaceKey};
use mw_space_walk::ring_shape_of;
use mw_transport::CART_KIND;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

mod ride;

/// 一个空间：方块，大环或载具，以及物理步结束时的真实姿态。
struct Hull<'a> {
    key: SpaceKey,
    space: &'a Space,
    pose: Pose,
    /// 载具有方块的范围；大环没有。
    bounds: Option<([i32; 3], [i32; 3])>,
}

impl Hull<'_> {
    fn grid(&self) -> Grid {
        match self.bounds {
            Some(_) => Grid::Straight,
            None => Grid::Ring(ring_shape_of(self.space)),
        }
    }
}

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
    /// 各空间的真实姿态，不含画面插值，按编号升序。
    fn hulls(&self, now_ms: u64) -> Vec<Hull<'_>> {
        let now = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
        let rings = self.ids.iter().filter_map(|(&key, &id)| {
            Some(Hull {
                key,
                space: self.spaces.get(key)?,
                pose: self.rig.pose(id, now)?,
                bounds: None,
            })
        });
        let fleet = self.yard.as_ref().map(|y| &y.fleet);
        let crafts = fleet.into_iter().flat_map(|f| {
            f.keys().filter_map(|key| {
                Some(Hull {
                    key,
                    space: self.spaces.get(key)?,
                    pose: f.pose(key)?,
                    bounds: Some(f.bounds(key)?),
                })
            })
        });
        let mut all: Vec<_> = rings.chain(crafts).collect();
        all.sort_by_key(|h| h.key);
        all
    }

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

impl VoxelGame {
    /// 推进踏上会动的空间的生物和小载具。每帧一次，在它们自己的走动、下落和战斗之后。
    pub(crate) fn step_passengers(&mut self, time: Interval) {
        let steps = steps_between(time.from, time.to);
        let host = &self.dim.spaces;
        if steps == 0 || self.remote_life.is_some() {
            return;
        }
        let hulls = host.hulls(time.to);
        if hulls.is_empty() && self.dim.actors.crew.is_empty() {
            return;
        }
        let registry = &*self.registry;
        let views: Vec<_> = hulls
            .iter()
            .map(|h| deck_view(h.space, registry, h.grid(), &self.physics))
            .collect();
        let down = host.dim_gravity_accel();
        let decks: Vec<Deck<'_>> = hulls
            .iter()
            .zip(&views)
            .map(|(h, view)| match h.bounds {
                Some(bounds) => Deck::craft(h.key, view, h.pose, bounds, down),
                None => {
                    let g = host.ring_external_gravity(h.key);
                    Deck::ring(h.key, view, (ring_shape_of(h.space), h.pose), g)
                }
            })
            .collect();
        let world = WorldView::new(self.dim.streamer.world(), registry);
        let walkers = self.walkers(&decks);
        let stage = Stage {
            decks: &decks,
            world: &world,
            materials: &self.physics,
            gravity: down,
            now_ms: time.to,
            steps,
        };
        let mut crew = std::mem::take(&mut self.dim.actors.crew);
        let moved = crew.step(&stage, &walkers);
        let actors = &mut self.dim.actors;
        for m in &moved {
            let (pos_mm, vel_mm_s) = m.place.mm();
            let mut pose = ActorPose {
                pos_mm,
                vel_mm_s,
                yaw_mdeg: m.place.yaw_mdeg,
            };
            if m.released {
                (pose.vel_mm_s[0], pose.vel_mm_s[2]) = (0, 0);
                // 不会自己走的（载具、敌怪）下一步听谁的由各自的宿主定。
                if walkers.iter().any(|w| w.id == m.id && w.speed_mm_s > 0) {
                    actors.set_actor_next_turn_ms(m.id, time.to + REST_MS);
                }
            } else if actors
                .record(m.id)
                .is_some_and(|r| r.next_turn_ms != u64::MAX)
            {
                actors.set_actor_next_turn_ms(m.id, u64::MAX);
            }
            actors.set_actor_pose(m.id, pose);
            actors.glides.forget(m.id);
        }
        actors.crew = crew;
    }

    /// 在册的，以及进了某个空间范围的。
    fn walkers(&self, decks: &[Deck<'_>]) -> Vec<Walker> {
        let actors = &self.dim.actors;
        let sim = self.sim_range();
        let riding = self.riding();
        let near = |r: &&ActorRecord| {
            let c = r.pose.chunk();
            let at = r.pose.pos_mm.map(|v| (v as f64) / 1_000.0);
            let keep_riding =
                Some(r.id) != riding || actors.kind_name(r.kind).is_some_and(rideable_on_deck);
            keep_riding
                && sim.contains(mw_world::ChunkPos::new(c.x, c.y, c.z))
                && (actors.crew.holds(r.id) || decks.iter().any(|d| d.covers(at)))
        };
        let all = actors.active_iter().filter(near);
        all.filter_map(|r| {
            let spec = actors.spec(r.kind)?;
            let kind = actors.kind_name(r.kind)?;
            let at = DVec3::from(r.pose.pos_mm.map(|v| (v as f64) / 1_000.0));
            if kind == CART_KIND && mw_transport::Cart::at(&Rails(self), at, 0.0).is_some() {
                return None;
            }
            let (p, size) = (&r.pose, [spec.half_width_mm, spec.height_mm]);
            let place = Place::from_mm(p.pos_mm, p.vel_mm_s, p.yaw_mdeg);
            Walker::of(r.id, kind, size, spec.speed_mm_s, place)
        })
        .collect()
    }

    /// 这只由会动的甲板带着走。
    pub(crate) fn on_deck(&self, id: u64) -> bool {
        self.dim.actors.crew.holds(id) || self.dim.spaces.riders.0.contains_key(&id)
    }

    /// 在会动的甲板上：坐骑和船可以骑，矿车等仍拒绝并提示原因。
    pub(crate) fn refuse_on_deck(&mut self, id: u64) -> bool {
        let held = self.on_deck(id);
        let rideable = self
            .actor_record(id)
            .and_then(|r| self.dim.actors.kind_name(r.kind))
            .is_some_and(rideable_on_deck);
        let refuse = held && !rideable;
        if refuse {
            let why = crate::i18n::tr("play.vehicle.on_deck");
            self.life.pending_notices.push(why);
        }
        refuse
    }

    /// 甲板上的生物按画面里的车身重新摆，跟着一起歪。
    pub(crate) fn stand_on_decks(&self, all: &mut [ActorRenderInstance]) {
        let actors = &self.dim.actors;
        let told = &self.dim.spaces.riders.0;
        if actors.crew.is_empty() && told.is_empty() {
            return;
        }
        let remote = self.remote_life.is_some();
        let now_ms = if remote {
            self.remote_space_ms()
        } else {
            self.dim.simulation.now_ms()
        };
        for a in all {
            let place = if remote {
                told.get(&a.id).map(|s| (s.space, s.at.to_array(), s.yaw))
            } else {
                let mine = actors.crew.aboard(a.id);
                mine.map(|(key, at, yaw)| (key, at, (f64::from(yaw) / 1_000.0).to_radians()))
            };
            let Some((key, at, yaw)) = place else {
                continue;
            };
            let Some(deck) = self.dim.spaces.seen(key, now_ms) else {
                continue;
            };
            a.pos = deck.point_out(at).map(|v| v as f32);
            let turn = DQuat::from_array(deck.turn_at(at).0).normalize();
            let own = DQuat::from_rotation_y(yaw);
            let (yaw, lean, roll) = (turn * own).to_euler(EulerRot::YXZ);
            a.yaw = yaw.rem_euclid(std::f64::consts::TAU) as f32;
            a.tilt = [lean as f32, roll as f32];
        }
    }
}
