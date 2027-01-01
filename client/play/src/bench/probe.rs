//! 可操作性判定与交互探针：真实 3x3 已加载碰撞 + 已网格化 + 移动/拆建验证。

use crate::game::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, Coord};

pub const DT: f32 = 1.0 / 60.0;

/// 检查玩家所在区块的 3x3 水平邻域是否均已加载且网格化，且脚下为真实已加载实心方块并落地。
pub fn playable_ready(game: &VoxelGame) -> bool {
    if !game.player().body.on_ground {
        return false;
    }
    let feet = game.player().body.pos;
    let below = BlockPos::new(
        feet.x.floor() as Coord,
        (feet.y - 0.1).floor() as Coord,
        feet.z.floor() as Coord,
    );
    let below_solid = game
        .block(below)
        .and_then(|id| game.registry().def(id))
        .is_some_and(|d| d.solid);
    if !below_solid {
        return false;
    }
    let cc = BlockPos::new(
        feet.x.floor() as Coord,
        feet.y.floor() as Coord,
        feet.z.floor() as Coord,
    )
    .chunk();
    if !game.is_chunk_loaded(below.chunk()) || !game.is_chunk_meshed(below.chunk()) {
        return false;
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            let p = ChunkPos::new(cc.x + dx, cc.y, cc.z + dz);
            if !game.is_chunk_loaded(p) || !game.is_chunk_meshed(p) {
                return false;
            }
        }
    }
    true
}

/// 检查目标区块集合是否 100% 已加载且已完成网格化（含全空区块）。
pub fn all_targets_ready(game: &VoxelGame, targets: &[ChunkPos]) -> (bool, usize, usize) {
    let mut loaded = 0usize;
    let mut meshed = 0usize;
    for &p in targets {
        if game.is_chunk_loaded(p) {
            loaded += 1;
        }
        if game.is_chunk_meshed(p) {
            meshed += 1;
        }
    }
    let ok = loaded == targets.len() && meshed == targets.len();
    (ok, loaded, meshed)
}

mod controls;
pub use controls::{break_nearby_block, place_nearby_block, verify_controls, verify_controls_with};

/// 检测玩家身体内部是否陷入已加载实心方块或跌出世界底部。
pub fn is_clipping(game: &VoxelGame) -> bool {
    let p = game.player().body.pos;
    if p.y < -64.0 || !p.is_finite() {
        return true;
    }
    for dy in [0.15f32, 1.0f32] {
        let cell = BlockPos::new(
            p.x.floor() as Coord,
            (p.y + f64::from(dy)).floor() as Coord,
            p.z.floor() as Coord,
        );
        if game
            .block(cell)
            .and_then(|id| game.registry().def(id))
            .is_some_and(|d| d.solid)
        {
            return true;
        }
    }
    false
}

/// 检查所有仍处于已加载状态的已确认编辑是否被回滚。
pub fn count_rollbacks(
    game: &VoxelGame,
    edits: &std::collections::HashMap<BlockPos, BlockId>,
) -> usize {
    let mut count = 0usize;
    for (&pos, &expected) in edits {
        if game.is_chunk_loaded(pos.chunk()) {
            if let Some(actual) = game.block(pos) {
                if actual != expected {
                    count += 1;
                }
            }
        }
    }
    count
}

/// 计算把当前朝向转向目标偏航角所需的水平鼠标增量。
pub fn yaw_delta_px(game: &VoxelGame, target_yaw: f32) -> f32 {
    let cur = game.player().look.yaw;
    let mut diff = (target_yaw - cur).rem_euclid(std::f32::consts::TAU);
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    let sens = game.player().cfg.sensitivity;
    if sens.abs() > 1e-9 {
        diff / sens
    } else {
        0.0
    }
}
