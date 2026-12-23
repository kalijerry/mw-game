//! 联机：生物和没人骑的小船、坐骑、脱轨矿车踏上会动的空间以后由 `mw-passengers` 推进。
//!
//! 台账里照旧记主世界的位置和速度；在甲板哪里另随载具查询告诉客户端，画面贴着车身画。

use super::Wildlife;
use crate::authority::decks::Land;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_fleet::RiderView;
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_passengers::{deck_view, steps_between, Deck, Place, Stage, Walker, WorldView, REST_MS};
use mw_physics::DEFAULT_BASE_GRAVITY;
use mw_runtime::ActorPose;
use mw_space::Grid;
use mw_space_store::SpaceKey;
use mw_transport::CART_KIND;
use mw_world::{BlockPos, ChunkPos};

const DOWN: [f64; 3] = [0.0, -DEFAULT_BASE_GRAVITY, 0.0];

/// 一次最多告诉客户端多少只。
const MOST: usize = 256;

impl AuthorityState {
    /// 每个固定步长一次，在载具推进之后：姿态是这一步结束时的。
    pub(in crate::authority) fn step_passengers(&mut self) -> Result<()> {
        if self.decks.is_empty() && self.wildlife.passengers.is_empty() {
            return Ok(());
        }
        let blocks = self.deck_blocks()?;
        let sim = self.sim_range();
        let now_ms = self.world.now_ms();
        let steps = steps_between(now_ms - u64::from(self.world.tick_ms()), now_ms);
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let land = Land(terrain);
        let hulls: Vec<_> = self.decks.all(now_ms).collect();
        let views: Vec<_> = hulls
            .iter()
            .map(|(_, d)| deck_view(d.space, &*blocks, d.placed.grid, &self.physics))
            .collect();
        let fleet = self.decks.yard.as_ref().map(|y| &y.fleet);
        let decks: Vec<Deck<'_>> = hulls
            .iter()
            .zip(&views)
            .filter_map(|((key, d), view)| {
                let (key, pose) = (SpaceKey(*key), d.placed.pose);
                Some(match d.placed.grid {
                    Grid::Ring(shape) => Deck::ring(key, view, (shape, pose), DOWN),
                    Grid::Straight => Deck::craft(key, view, pose, fleet?.bounds(key)?, DOWN),
                })
            })
            .collect();
        let world = WorldView::new(&land, &*blocks);
        let stage = Stage {
            decks: &decks,
            world: &world,
            materials: &self.physics,
            gravity: DOWN,
            now_ms,
            steps,
        };
        let railed = |p: BlockPos| {
            let names = &self.block_names;
            let name =
                |p| mw_world::BlockAccess::block(&land, p).and_then(|b| names.get(b.0 as usize));
            [p, p.offset([0, 1, 0])]
                .into_iter()
                .any(|p| name(p).is_some_and(|n| super::fall::is_rail(n)))
        };
        let walkers = self.wildlife.walkers(&decks, &railed, sim.as_ref());
        self.wildlife.carry(&stage, &walkers);
        Ok(())
    }
}

impl Wildlife {
    /// 在会动的甲板上，或刚从上面滑下来：由物理推进，别处不要挪动它。
    pub(in crate::authority) fn carried(&self, id: u64) -> bool {
        self.passengers.holds(id)
    }

    /// 站在各个空间哪里，交给客户端画。
    pub(in crate::authority) fn riders_near(
        &self,
        near: impl Fn([f64; 3]) -> bool,
    ) -> Vec<RiderView> {
        let book = self.actors.book();
        let seen = book.active().filter_map(|r| {
            let (space, at, yaw_mdeg) = self.passengers.aboard(r.id)?;
            near(r.pose.pos_mm.map(|v| v as f64 / 1_000.0)).then_some(RiderView {
                id: r.id,
                space: space.0,
                at: at.map(|v| v as f32),
                yaw_mdeg,
            })
        });
        seen.take(MOST).collect()
    }

    fn walkers(
        &self,
        decks: &[Deck<'_>],
        railed: &dyn Fn(BlockPos) -> bool,
        sim: Option<&mw_world::sim_range::SimRange>,
    ) -> Vec<Walker> {
        let (names, specs) = (self.actors.names(), self.actors.specs());
        let active = self.actors.book().active().filter(|r| {
            let c = r.pose.chunk();
            !self.ridden(r.id) && sim.is_none_or(|s| s.contains(ChunkPos::new(c.x, c.y, c.z)))
        });
        active
            .filter_map(|r| {
                let who = {
                    let (p, spec) = (&r.pose, specs.get(&r.kind)?);
                    let place = Place::from_mm(p.pos_mm, p.vel_mm_s, p.yaw_mdeg);
                    let size = [spec.half_width_mm, spec.height_mm];
                    Walker::of(r.id, names.name(r.kind)?, size, spec.speed_mm_s, place)?
                };
                let near = || decks.iter().any(|d| d.covers(who.place.at));
                let on_rails = || {
                    let [x, y, z] = r.pose.pos_mm.map(|v| v.div_euclid(1_000));
                    names.name(r.kind) == Some(CART_KIND) && railed(BlockPos::new(x, y, z))
                };
                ((self.carried(r.id) || near()) && !on_rails()).then_some(who)
            })
            .collect()
    }

    fn carry(&mut self, stage: &Stage<'_>, walkers: &[Walker]) {
        for m in self.passengers.step(stage, walkers) {
            let (id, (pos_mm, vel_mm_s)) = (m.id, m.place.mm());
            let mut pose = ActorPose {
                pos_mm,
                vel_mm_s,
                yaw_mdeg: m.place.yaw_mdeg,
            };
            let turn = if m.released {
                (pose.vel_mm_s[0], pose.vel_mm_s[2]) = (0, 0);
                let own = walkers.iter().any(|w| w.id == id && w.speed_mm_s > 0);
                own.then_some(stage.now_ms + REST_MS)
            } else {
                let r = self.actors.book().get(id);
                r.filter(|r| r.next_turn_ms != u64::MAX).map(|_| u64::MAX)
            };
            if let Some(next_turn_ms) = turn {
                self.run_actor_op(ActorOp::SetNextTurn { id, next_turn_ms });
            }
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
