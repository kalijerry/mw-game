//! 联机的坠落伤害：位置由客户端走、服务端逐步核对，落差也在核对通过的步子上算。
//!
//! 规则与单机 `mw_player` 的身体一致：离地后记最高点，踩到实地时按落差扣血；进液体、
//! 攀爬、滑翔、乘坐、弹跳垫、升降台和被挪位置都让落差从当前高度重新算。伤害公式来自 `mw_vitals`，
//! 饰品、菜肴和护甲减免与单机同一份。

use super::lift::lift_hop;
use super::motion::{clear_with_height, STAND_HEIGHT};
use super::PlayerPose;
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::block_table::reference;
use crate::authority::state::AuthorityState;
use mw_mod_blocks::utility::BOUNCE_PAD;
use mw_mod_terrain::TerrainRead;
use mw_mod_vitals::{fall_damage, DamageSource};
use mw_session::PlayerId;
use mw_wire::LiftDir;
use mw_world::BlockId;
use mw_world::{walk::is_climbable, Aabb, BlockAccess, BlockPos, BlockRegistry, Coord, UNITS};

/// 脚下探这么深没有挡身体的东西就算离地，米。
const PROBE: f64 = 0.05;
/// 身体半宽与够梯子的距离，米，同 `mw_player`。
const HALF: f64 = 0.3;
const GRASP: f64 = 0.3;

/// 一步走到了什么上面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Under {
    /// 实地：结算落差。
    Ground,
    /// 液体、梯子之类：落差作废。
    Soft,
    Air,
}

/// 一名玩家从哪么高掉下来。
#[derive(Default)]
pub(super) struct Fall {
    /// 上一步核对通过的位置和离地后的最高点。
    seen: Option<([f64; 3], f64)>,
}

impl Fall {
    /// 走了 `from → to` 一步，返回这一步落地的落差（格）。`from` 和记着的对不上，说明人是
    /// 被别的东西挪过去的（传送、下车、复活），从 `from` 重新记。
    pub(super) fn step(&mut self, from: [f64; 3], to: [f64; 3], under: Under) -> f64 {
        let apex = match self.seen {
            Some((at, apex)) if at == from => apex,
            _ => from[1],
        };
        let apex = apex.max(to[1]);
        let fell = if under == Under::Ground {
            apex - to[1]
        } else {
            0.0
        };
        let apex = if under == Under::Air { apex } else { to[1] };
        self.seen = Some((to, apex));
        fell
    }
}

impl AuthorityState {
    /// 采纳了一步之后按落差扣血。`lift` 是这一步报的升降台方向，采纳后的位姿里已经没有它。
    pub(super) fn note_fall(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        from: [f64; 3],
        lift: Option<LiftDir>,
    ) {
        let Some(pose) = self.presence.0.get(&id).map(|p| p.pose) else {
            return;
        };
        // 乘升降台换层不是掉下去的，落差从新的一层重新算。
        let carried = self.omni_carried(id);
        let under = if lift_hop(self, from, pose.feet, lift) {
            Under::Soft
        } else {
            self.under(id, ticket, &pose)
        };
        let Some(p) = self.presence.0.get_mut(&id) else {
            return;
        };
        // 带着万象仪，或空中刚丢下它还没落地，都当作接住了。
        let soft = p.walk.cushion.step(carried, under == Under::Air);
        let under = if soft { Under::Soft } else { under };
        let fell = p.walk.fall.step(from, pose.feet, under);
        let mut amount = fall_damage(self.life.vitals.state.config(), fell as f32);
        if let Some(core) = self.players.state.core(id.0) {
            let reg = self.players.registry();
            let worn = core.active().loadout(reg);
            amount = worn.fall_damage(amount);
            let ench = core
                .active()
                .armor_enchant_summary(reg, self.suspended_armor(id));
            amount = mw_items::enchant::apply_feather_drop_damage(
                amount,
                ench.fall_reduction_permille,
                ench.wind_glide,
                fell.max(0.0).floor() as u32,
            );
        }
        if let Some(fx) = self.status_effects(id) {
            amount = crate::authority::life_env::adjusted_fall_damage(amount, fx);
        }
        if under == Under::Ground && fell >= 0.5 && !self.creative(id) {
            self.trample_under_feet(pose.feet);
        }
        if amount == 0 || self.mode_flight(id) || !self.server.srv_world.gamerules.fall_damage {
            return;
        }
        // 已经死了或刚进场还没有体征时不算。
        if let Err(e) = self.hurt(id, amount, DamageSource::Fall) {
            eprintln!("fall damage skipped: {e:#}");
        }
    }

    fn trample_under_feet(&mut self, feet: [f64; 3]) {
        let under = [
            feet[0].floor() as Coord,
            (feet[1] - 0.1).floor() as Coord,
            feet[2].floor() as Coord,
        ];
        let edits = {
            let (Ok(blocks), Ok(snap)) = (self.physics_blocks(), self.terrain_snapshot()) else {
                return;
            };
            let view = crate::authority::wildlife::physics_view::Cells {
                terrain: snap,
                blocks: &blocks,
            };
            mw_mod_voxel_sim::trample_farmland(&view, under)
        };
        if let Some(sets) = edits {
            let grouped = crate::authority::terrain::bulk::group(&sets);
            if let Err(e) = self.land_bulk(&grouped) {
                eprintln!("farmland trample skipped: {e:#}");
            }
        }
    }

    fn under(&self, id: PlayerId, ticket: &[u8; 32], pose: &PlayerPose) -> Under {
        let feet = pose.feet;
        if pose.aboard.is_some()
            || self.mode_flight(id)
            || self.allowance(id).fly
            || self.wildlife.rides(id.0)
        {
            return Under::Soft;
        }
        if self.soft_at(id, pose) {
            return Under::Soft;
        }
        let low = [feet[0], feet[1] - PROBE, feet[2]];
        if clear_with_height(self, ticket, feet, low, STAND_HEIGHT) {
            Under::Air
        } else {
            Under::Ground
        }
    }

    /// 这个位置上有没有接得住人的东西：液体、可爬的方块或机器梯子、滑翔、弹跳垫。
    fn soft_at(&self, id: PlayerId, pose: &PlayerPose) -> bool {
        let feet = pose.feet;
        let gliding = self.players.state.core(id.0).is_some_and(|c| {
            let held = c
                .active()
                .held()
                .map(|s| self.players.registry().get(s.item));
            held.is_some_and(|d| d.key == "glider")
        }) || (pose.prone && !pose.crouching && self.wearing_usable_aero_glider(id));
        // 滑翔只看手上拿的，潜行与否都算，和客户端的下落物理一致。
        if gliding {
            return true;
        }
        let (Ok(snap), Ok(reg)) = (self.terrain_snapshot(), reference()) else {
            return false;
        };
        let lo = feet.map(|c| c.floor() as Coord - 2);
        let hi = feet.map(|c| c.floor() as Coord + 3);
        let terrain =
            LocalTerrain::gather(snap, &self.catalog.block_table, &self.chunk_revs, lo, hi);
        let world = Named {
            terrain: &terrain,
            names: &self.catalog.block_names,
            reg,
        };
        let cell =
            |x: f64, y: f64, z: f64| BlockPos::new(x.floor() as _, y.floor() as _, z.floor() as _);
        let [x, y, z] = feet;
        let cells = [cell(x, y + 0.1, z), cell(x, y + 1.0, z)];
        let liquid = cells
            .iter()
            .any(|&c| world.block(c).is_some_and(|b| reg.is_liquid(b)));
        let climbing = cells.iter().any(|&c| {
            let def = world.block(c).and_then(|b| reg.def(b));
            def.is_some_and(|d| is_climbable(&d.name))
        });
        let mobility_soft = [
            cell(x, y, z),
            cell(x, y + 1.0, z),
            cell(x, y - 0.05, z),
            cell(x, y - 1.0, z),
        ]
        .iter()
        .any(|&c| {
            let def = world.block(c).and_then(|b| reg.def(b));
            def.is_some_and(|d| mw_player::is_mobility_fall_safe(&d.name, pose.crouching))
        });
        let honey_wall = [
            (HALF + 0.06, 0.0),
            (-(HALF + 0.06), 0.0),
            (0.0, HALF + 0.06),
            (0.0, -(HALF + 0.06)),
        ]
        .into_iter()
        .any(|(dx, dz)| {
            [0.2, 1.0].into_iter().any(|dy| {
                let def = world
                    .block(cell(x + dx, y + dy, z + dz))
                    .and_then(|b| reg.def(b));
                def.is_some_and(|d| mw_sandbox::signal_names::is_honey_block(&d.name))
            })
        });
        let pad = !pose.crouching
            && [cell(x, y, z), cell(x, y - 1.0, z)].iter().any(|&c| {
                let def = world.block(c).and_then(|b| reg.def(b));
                def.is_some_and(|d| d.name.strip_prefix("base:") == Some(BOUNCE_PAD))
            });
        liquid || climbing || pad || mobility_soft || honey_wall || ladder_near(&world, reg, feet)
    }
}

/// 按登记表编号读世界里的方块：权威端的区块用自己的编号，规则认名字。
struct Named<'a> {
    terrain: &'a LocalTerrain,
    names: &'a [String],
    reg: &'a mw_world::Registry,
}

impl BlockAccess for Named<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let id = self.terrain.block([pos.x, pos.y, pos.z].map(|v| v as _))?;
        self.reg.lookup(self.names.get(id.0 as usize)?)
    }
}

/// 身体旁边够得着机器上的梯子。
fn ladder_near(world: &dyn BlockAccess, reg: &dyn BlockRegistry, feet: [f64; 3]) -> bool {
    let reach = HALF + GRASP;
    let min = [feet[0] - reach, feet[1], feet[2] - reach];
    let max = [feet[0] + reach, feet[1] + STAND_HEIGHT, feet[2] + reach];
    let axis = |i: usize| min[i].floor() as Coord..=max[i].floor() as Coord;
    axis(0).any(|x| {
        axis(1).any(|y| {
            axis(2).any(|z| {
                let at = [x, y, z];
                let boxes = mw_world::hull::climb_boxes(world, reg, BlockPos::new(x, y, z));
                boxes.iter().any(|b: &Aabb| {
                    (0..3).all(|i| {
                        let base = at[i] as f64;
                        let lo = base + f64::from(b.min[i]) / f64::from(UNITS);
                        let hi = base + f64::from(b.max[i]) / f64::from(UNITS);
                        min[i] < hi && max[i] > lo
                    })
                })
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: f64) -> [f64; 3] {
        [0.0, y, 0.0]
    }

    #[test]
    fn only_landing_on_ground_counts_the_drop() {
        let mut fall = Fall::default();
        assert_eq!(fall.step(at(10.0), at(8.0), Under::Air), 0.0);
        assert_eq!(fall.step(at(8.0), at(4.0), Under::Ground), 6.0);
        // 水里接住，再落地不带旧落差。
        assert_eq!(fall.step(at(4.0), at(20.0), Under::Ground), 0.0);
        assert_eq!(fall.step(at(20.0), at(12.0), Under::Air), 0.0);
        assert_eq!(fall.step(at(12.0), at(11.0), Under::Soft), 0.0);
        assert_eq!(fall.step(at(11.0), at(10.0), Under::Ground), 1.0);
    }

    #[test]
    fn being_moved_elsewhere_restarts_the_drop() {
        let mut fall = Fall::default();
        fall.step(at(30.0), at(29.0), Under::Air);
        assert_eq!(fall.step(at(5.0), at(5.0), Under::Ground), 0.0);
    }
}
