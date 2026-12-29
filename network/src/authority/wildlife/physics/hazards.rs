//! 服务端物理步中的火焰蔓延、雷暴避雷针引雷与结冰/融冰接线。

use super::super::physics_view::{Cells, PhysicsBlocks};
use mw_mod_voxel_sim::{PhysicsRead, PhysicsState, Pos, SimWindow};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, FrostEnv, Precipitation};
use std::collections::BTreeMap;

/// 默认每个区块柱每秒的落雷概率分母（与天气周期配合保持克制）。
const THUNDER_CHANCE_DEN: u64 = 128;

/// 在当前天气与时钟窗口内采集火焰、霜冻与雷暴导致的方块写入。
#[allow(clippy::too_many_arguments)]
pub(super) fn collect_env_hazards(
    state: &mut PhysicsState,
    view: &Cells<'_>,
    blocks: &PhysicsBlocks,
    win: SimWindow,
    active_chunks: &[ChunkPos],
    all_chunks: &[ChunkPos],
    raining: bool,
    thundering: bool,
    kind: impl Fn(Coord, Coord) -> Precipitation,
) -> BTreeMap<Pos, BlockId> {
    let mut out = BTreeMap::new();
    for (p, b) in state.step_fire(view, win, active_chunks, raining, &kind) {
        out.insert(p, b);
    }
    let env_at = |pos: BlockPos| FrostEnv {
        cold: kind(pos.x, pos.z).at_height(pos.y) == Precipitation::Snow,
        sky_exposed: is_sky_open(view, blocks, pos),
        block_light: local_heat_light(view, blocks, pos),
    };
    for (p, b) in state.step_frost(view, win, active_chunks, env_at) {
        out.insert(p, b);
    }
    for strike in state.step_thunder(view, win, all_chunks, thundering, THUNDER_CHANCE_DEN) {
        if let Some((p, b)) = strike.ignite {
            out.insert([p.x, p.y, p.z], b);
        }
        for (p, b) in strike.deoxidize {
            out.insert([p.x, p.y, p.z], b);
        }
    }
    out
}

fn is_sky_open(view: &Cells<'_>, blocks: &PhysicsBlocks, pos: BlockPos) -> bool {
    let max_y = pos.y.saturating_add(32);
    (pos.y + 1..=max_y).all(|y| {
        view.block([pos.x, y, pos.z])
            .is_none_or(|b| !blocks.is_opaque(b))
    })
}

/// 估算 `pos` 周围 3 格曼哈顿距离内的最强热光源亮度（足以判定 ≥12 的融冰热源）。
fn local_heat_light(view: &Cells<'_>, blocks: &PhysicsBlocks, pos: BlockPos) -> u8 {
    let mut best = 0u8;
    for dx in -3..=3i32 {
        let left = 3 - dx.abs();
        for dy in -left..=left {
            let left2 = left - dy.abs();
            for dz in -left2..=left2 {
                let q = [
                    pos.x + Coord::from(dx),
                    pos.y + Coord::from(dy),
                    pos.z + Coord::from(dz),
                ];
                let Some(id) = view.block(q) else { continue };
                let emit = blocks.emission(id);
                let dist = (dx.abs() + dy.abs() + dz.abs()) as u8;
                best = best.max(emit.saturating_sub(dist));
            }
        }
    }
    best
}
