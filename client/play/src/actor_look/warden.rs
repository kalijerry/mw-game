//! 界核守卫和炽隙守卫不走通用生物造型：这里给它们的专用模块备齐贴图和这一帧看到的样子。

use crate::game::VoxelGame;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::sentinel::{SentinelSight, SENTINEL_KIND, SENTINEL_TILE_SLOTS};
use mw_scene::voxel::warden::{WardenSight, WARDEN_KIND, WARDEN_TILE_SLOTS};
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 脚下这么深以内有实地就算落地，格。
const GROUND_REACH: [f64; 2] = [0.1, 0.9];
/// 炽隙守卫自带的暖光下限：堡垒里没有天光，不垫一层就只剩一团黑影。
const SENTINEL_GLOW: u8 = 10 * 17;

impl VoxelGame {
    /// 守卫六张贴图的驻留槽；内容包缺任何一张返回空。
    pub fn warden_tiles(&self) -> Option<[u16; 6]> {
        let mut tiles = [0; 6];
        for (slot, name) in tiles.iter_mut().zip(WARDEN_TILE_SLOTS) {
            let id = self
                .models
                .icon_id(&format!("base:creature_warden_{name}"))?;
            *slot = self.slots.slot(id);
        }
        Some(tiles)
    }

    /// 实例是不是归专用造型画的守卫。
    pub fn is_warden(actor: &ActorRenderInstance) -> bool {
        actor.kind_name == WARDEN_KIND
    }

    /// 一只守卫这一帧的位置、落地与否、受击和亮度；`yaw` 是平滑过的朝向。
    pub fn warden_sight(&self, actor: &ActorRenderInstance, yaw: f32) -> WardenSight {
        let [x, y, z] = actor.pos;
        let world = self.dim.streamer.world();
        let cell = |dy: f64| {
            BlockPos::new(
                x.floor() as Coord,
                (y + dy).floor() as Coord,
                z.floor() as Coord,
            )
        };
        let solid = |p: BlockPos| {
            let def = self.block(p).and_then(|id| self.registry().def(id));
            def.is_some_and(|d| d.solid)
        };
        let light = world.light_or_sky(cell(1.5), self.registry());
        WardenSight {
            id: actor.id,
            feet: actor.pos,
            yaw,
            grounded: GROUND_REACH.iter().any(|&d| solid(cell(-d))),
            hurt: self.actor_hurt(actor.id),
            light: [light.block * 17, light.sky * 17],
        }
    }

    /// 炽隙守卫六张贴图的驻留槽；内容包缺任何一张返回空。
    pub fn sentinel_tiles(&self) -> Option<[u16; 6]> {
        let mut tiles = [0; 6];
        for (slot, name) in tiles.iter_mut().zip(SENTINEL_TILE_SLOTS) {
            let id = self
                .models
                .icon_id(&format!("base:creature_sentinel_{name}"))?;
            *slot = self.slots.slot(id);
        }
        Some(tiles)
    }

    /// 实例是不是归专用造型画的炽隙守卫。
    pub fn is_sentinel(actor: &ActorRenderInstance) -> bool {
        actor.kind_name == SENTINEL_KIND
    }

    /// 一只炽隙守卫这一帧的位置、受击和亮度。
    pub fn sentinel_sight(&self, actor: &ActorRenderInstance, yaw: f32) -> SentinelSight {
        let seen = self.warden_sight(actor, yaw);
        SentinelSight {
            id: seen.id,
            feet: seen.feet,
            yaw: seen.yaw,
            hurt: seen.hurt,
            light: [seen.light[0].max(SENTINEL_GLOW), seen.light[1]],
        }
    }
}
