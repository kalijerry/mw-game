//! 每帧的移动：在主世界走，或在附着空间里走，并处理两者之间的切换。
use super::{SpaceHost, Stash};
use crate::game::VoxelGame;
use crate::survival::{Hand, Survival};
use glam::Vec3;
use mw_player::CellVec;
use mw_player::{
    Carried, FrameInput, FrameOutput, Medium, MiningEvent, MoveInput, Player, Surface, UseAction,
    VoxelView, WorldView,
};
use mw_space::Grid;
use mw_space_walk::{Rider, SurfaceConstraint};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
mod walk_2;

/// 熔星炉维修环使用的显式可移除磁力靴约束（决策 0011 §5.1）。
/// 熔星炉位于主世界重力场内且转速很慢（周期 240 s，ω²r ≈ 0.048）；
/// 吸力大于主世界重力（含旧手感 32），以保持环底与环侧可巡检行走；
/// 作用距离收紧至 0.5 格，从环顶起跳即可按主世界重力平滑落回。
const FORGE_MAG_BOOTS: SurfaceConstraint = SurfaceConstraint::mag_boots(40.0, 0.5);

/// 主世界用来推人、找落脚处和挡镜头的视图：没载入的地方当空气。
///
/// 走路的视图把没载入当实心，免得掉进还没生成的地面；用它来推人，会把环上的人从虚无里挤开。
pub(crate) struct Loaded<'a, W: BlockAccess, R: BlockRegistry>(pub(crate) WorldView<'a, W, R>);

impl<W: BlockAccess, R: BlockRegistry> VoxelView for Loaded<'_, W, R> {
    fn medium(&self, c: CellVec) -> Medium {
        match self.0.world.block(BlockPos::new(c.x, c.y, c.z)) {
            None => Medium::Air,
            Some(_) => self.0.medium(c),
        }
    }

    fn solid_height(&self, c: CellVec) -> f32 {
        self.0.solid_height(c)
    }

    /// 只有整机按真实外形推人，从机器底下经过不会被整格挤开；其余方块仍从格底算到顶。
    /// 桥沿的上半砖要是只算上半块，环上的人会贴到砖沿底下，起跳时没有往前的速度，跳不回桥上。
    fn collision_boxes(&self, c: CellVec) -> Option<Vec<mw_player::Aabb>> {
        let at = BlockPos::new(c.x, c.y, c.z);
        mw_world::hull_top_mm(self.0.world, self.0.registry, at)?;
        self.0.collision_boxes(c)
    }

    fn surface(&self, c: CellVec) -> Surface {
        self.0.surface(c)
    }

    fn material(&self, c: CellVec) -> mw_physics::MaterialId {
        self.0.material(c)
    }

    fn current(&self, c: CellVec) -> glam::Vec2 {
        self.0.current(c)
    }
}

impl SpaceHost {
    /// 一帧开头：玩家还在上一帧交出去的位置，就换回格子坐标；被传送走了就算离开空间。
    fn restore(&mut self, player: &mut Player) {
        let Some(Stash {
            inner,
            shown,
            on_ground,
            crouching,
        }) = self.stash.take()
        else {
            return;
        };
        // 脚下的载具放回了世界，或撞没了：人留在主世界的原处。
        let gone = |k| self.spaces.get(k).is_none();
        if self.rider.current().is_none_or(gone) {
            self.rider = Rider::default();
            return;
        }
        let Some(shown) = shown else {
            player.carry(inner);
            player.body.on_ground = on_ground;
            player.body.crouching = crouching;

            return;
        };
        if player.body.pos != shown.pos {
            self.rider = Rider::default();
            return;
        }
        // 别处改过的速度（击退）和视角补到格子坐标里。
        let kick = player.body.vel - shown.vel;
        let look = player.look;
        player.carry(inner);
        if kick != Vec3::ZERO {
            player.body.vel += self.rider.turn_in(player, kick);
        }
        let limit = player.cfg.pitch_limit;
        let pitch = player.look.pitch + look.pitch - shown.look.pitch;
        player.look.pitch = pitch.clamp(-limit, limit);
        player.look.yaw += look.yaw - shown.look.yaw;
    }

    /// 一帧结尾：记下格子坐标，把主世界坐标交给其余部分。
    fn stow(&mut self, player: &mut Player) {
        if self.rider.current().is_none() {
            return;
        }
        let inner = Carried {
            pos: player.body.pos,
            previous: player.previous(),
            vel: player.body.vel,
            look: player.look,
        };
        let shown = self.rider.outer(player);
        player.carry(shown);
        self.stash = Some(Stash {
            inner,
            shown: Some(shown),
            on_ground: player.body.on_ground,
            crouching: player.body.crouching,
        });
    }
}
