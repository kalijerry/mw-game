//! 停住的服务端不认下落：到机位下面找出地面，直接传过去。

use crate::tool_world::ToolWorld;
use crate::voxel_view as view;
use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{coord, BlockPos, BlockRegistry};
use std::time::{Duration, Instant};

/// 玩家身体宽度的一半。
const HALF_WIDTH: f32 = 0.3;
/// 最高从这里往下找地面。
const LOOK_FIRST: f32 = 150.;
/// 一次往下看多高，也是找不到时往下挪的距离。
const LOOK_STEP: f32 = 56.;
/// 区块个数连续这么多帧不变才算收齐。
const ARRIVED: u32 = 60;

/// 把人送到 `from` 正下方的地面上，返回脚的高度。一次只能看到上下几个区块，
/// 没找到地面就往下挪一段再找。
pub(super) fn land(world: &mut ToolWorld, gpu: &mut Renderer, from: Vec3) -> Result<f32, String> {
    let mut height = from.y.min(LOOK_FIRST);
    let ground = loop {
        let high = from.with_y(height);
        world.travel(high)?;
        arrive(world, gpu, high)?;
        let top = height as i32 + if height < from.y { LOOK_STEP as i32 } else { 0 };
        let found = stand_height(&world.game, high, top, height as i32 - LOOK_STEP as i32);
        if let Some(y) = found {
            break y;
        }
        height -= LOOK_STEP;
        if height < -LOOK_STEP {
            return Err("机位下面没有地面".into());
        }
    };
    let feet = from.with_y(ground as f32 + 1.);
    world.travel(feet)?;
    Ok(feet.y)
}

/// 身体压着的几列里最高的实心格：人跨在格线上时停在高的那一边。
fn stand_height(game: &VoxelGame, at: Vec3, top: i32, bottom: i32) -> Option<i32> {
    let solid = |x: f32, y: i32, z: f32| {
        let cell = mw_player::cell_at(Vec3::new(x, at.y, z).as_dvec3());
        let id = game.block(BlockPos::new(cell.x, coord(y), cell.z));
        id.is_some_and(|id| game.registry().is_solid(id))
    };
    let edges = |v: f32| [v - HALF_WIDTH, v + HALF_WIDTH];
    (bottom..=top).rev().find(|&y| {
        edges(at.x)
            .iter()
            .any(|&x| edges(at.z).iter().any(|&z| solid(x, y, z)))
    })
}

/// 人停在 `at`，等周围的区块收齐。
fn arrive(world: &mut ToolWorld, gpu: &mut Renderer, at: Vec3) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(120);
    let (mut calm, mut loaded) = (0, 0);
    while calm < ARRIVED {
        if Instant::now() >= deadline {
            return Err("机位的区块迟迟没有到".into());
        }
        world.game.player_mut().teleport(at);
        // 等待时出的网格照样交给显卡，丢了就缺区块。
        let mut out = world.frame(&FrameInput::default(), 0.);
        view::upload(gpu, &mut world.game, &mut out);
        let now = world.game.loaded_chunks().len();
        calm = if std::mem::replace(&mut loaded, now) == now && now > 0 {
            calm + 1
        } else {
            0
        };
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
