//! 小船与矿车两种运动状态的统一外壳，以及矿车看铁轨用的世界视图。

use crate::game::VoxelGame;
use glam::DVec3;
use mw_player::CellVec;
use mw_player::{FrameInput, WorldView};
use mw_transport::{
    Boat, BoatDrive, BoatParams, CartDrive, CartParams, Mount, MountDrive, MountParams, Rail,
    RailView, Wagon, BOAT_SEAT_UP, CART_SEAT_UP, MOUNT_SEAT_UP,
};
use mw_world::{BlockPos, BlockRegistry};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Motion {
    Boat(Boat),
    Cart(Wagon),
    Mount(Mount),
}

impl Motion {
    pub(crate) fn pos(&self) -> DVec3 {
        match self {
            Self::Boat(b) => b.pos,
            Self::Cart(c) => c.pos(),
            Self::Mount(m) => m.pos,
        }
    }

    /// 车头朝向，按玩家视角约定。
    pub(crate) fn yaw(&self) -> f32 {
        match self {
            Self::Boat(b) => b.yaw,
            Self::Cart(c) => c.yaw(),
            Self::Mount(m) => m.yaw,
        }
    }

    /// 乘坐者脚底的位置。
    pub(crate) fn seat(&self) -> DVec3 {
        let up = match self {
            Self::Boat(_) => BOAT_SEAT_UP,
            Self::Cart(_) => CART_SEAT_UP,
            Self::Mount(_) => MOUNT_SEAT_UP,
        };
        self.pos() + DVec3::Y * f64::from(up)
    }
}

/// 世界里的铁轨。没装载的区块读不到方块，也就没有铁轨。
pub(crate) struct Rails<'a>(pub(crate) &'a VoxelGame);

impl RailView for Rails<'_> {
    fn rail(&self, c: CellVec) -> Option<Rail> {
        let id = self.0.block(BlockPos::new(c.x, c.y, c.z))?;
        match self.0.registry().def(id)?.name.as_str() {
            mw_sandbox::rail::RAIL_BLOCK => Some(Rail::Plain),
            mw_sandbox::rail::BOOSTER_BLOCK => Some(Rail::Booster),
            mw_sandbox::rail::DETECTOR_BLOCK => Some(Rail::Detector),
            mw_sandbox::rail::ACTIVATOR_BLOCK => Some(Rail::Activator),
            _ => None,
        }
    }
}

/// 推进一辆载具；`input` 只在本地玩家驾驶它时给出，`flip` 是刚按下后退键。
pub(crate) fn advance(
    game: &VoxelGame,
    m: &mut Motion,
    input: Option<&FrameInput>,
    flip: bool,
    dt: f32,
) {
    let physics = &game.player.cfg.physics;
    let (forward, right) = input.map_or((0.0, 0.0), |i| (i.movement.forward, i.movement.right));
    match m {
        Motion::Boat(b) => {
            let view = WorldView::new(game.dim.streamer.world(), &*game.registry);
            let drive = BoatDrive {
                throttle: forward,
                turn: right,
            };
            b.step(&view, &BoatParams::default(), physics, drive, dt);
        }
        Motion::Cart(c) => {
            let drive = CartDrive {
                throttle: forward,
                turn: right,
                flip,
            };
            let view = WorldView::new(game.dim.streamer.world(), &*game.registry);
            let (rails, p) = (Rails(game), CartParams::default());
            c.step(&view, &rails, &p, physics, drive, dt);
        }
        Motion::Mount(m) => {
            let view = WorldView::new(game.dim.streamer.world(), &*game.registry);
            let drive = MountDrive {
                throttle: forward,
                turn: right,
                jump: input.is_some_and(|i| i.movement.jump),
            };
            m.step(&view, &MountParams::default(), physics, drive, dt);
        }
    }
}
