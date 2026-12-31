//! `MW_DEMO=glow`：面朝北的全封闭暗屋。右边一道隔墙，墙外丢一个彩色发光块，
//! 墙里地上丢火把、插一支箭，看会动的光源照多远、是什么颜色、会不会漏过墙。

use crate::moving::Moving;
use mw_play::VoxelGame;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_world::{coord, BlockPos, BlockRegistry};

/// 屋子向前、向两边、向上各多少格。
const DEEP: i32 = 14;
const SIDE: i32 = 7;
const HIGH: i32 = 5;
/// 隔墙在右边第几格。
const WALL: i32 = 3;

pub(super) fn build(game: &mut VoxelGame) {
    let feet = mw_player::cell_at(game.player().body.pos);
    for z in -DEEP..=3 {
        for x in -SIDE..=SIDE {
            for y in -1..=HIGH {
                let shell = z == -DEEP || z == 3 || x.abs() == SIDE || y == HIGH;
                let partition = x == WALL && (-6..=-3).contains(&z);
                let name = match y {
                    -1 => "base:marble",
                    _ if shell || partition => "base:brick",
                    _ => "base:air",
                };
                let Some(id) = game.registry().lookup(name) else {
                    continue;
                };
                let at = BlockPos::new(feet.x + coord(x), feet.y + coord(y), feet.z + coord(z));
                game.set_block(at, id);
            }
        }
    }
}

/// 放掉落物，返回要一起画的箭。
pub(super) fn stage(game: &VoxelGame, moving: &mut Moving) -> Vec<ActorRenderInstance> {
    let feet = mw_player::cell_at(game.player().body.pos);
    let at = |x: f64, z: f64| {
        [
            feet.x as f64 + 0.5 + x,
            feet.y as f64,
            feet.z as f64 + 0.5 + z,
        ]
    };
    let things = [("torch", -3., -6.), ("warp_gate_core", 4., -10.)];
    let drops: Vec<_> = (1..)
        .zip(things)
        .filter_map(|(id, (key, x, z))| {
            let item = game.items().id(key)?;
            game.staged_drop(id, item.0, at(x, z))
        })
        .collect();
    moving.stage_drops(&drops);
    vec![ActorRenderInstance {
        id: 1,
        kind_name: "base:shot_arrow".to_owned(),
        pos: at(0., -10.),
        yaw: 0.6,
        tilt: [0.; 2],
        half_width: 0.1,
        height: 0.2,
    }]
}
