//! 下落体停稳回写宿主空间、非整格碎裂判定与越界离舱外层交接。
use crate::math::{block_pos, to_ring_cell};
use crate::trigger::{is_full_support_at, is_solid_at, SpaceQueue};
use crate::types::{BrokenBlock, ExitedBody, FallingBody, SettledBlock, StepOutcome};
use mw_ring::PlaceCheck;
use mw_space::{Grid, Placed};
use mw_space_store::Space;
use mw_world::{BlockId, BlockRegistry, AIR};
use std::collections::BTreeSet;

/// 目标落点检查结果。
enum LandingCheck {
    /// 全部格子均可原子写入。
    Clear,
    /// 目标格被另一个新落定的整格实心方块占用（并发堆叠），应沿法线退一步继续模拟而不碎裂。
    BlockedByFullSolid,
    /// 目标格被非整格方块占用、支撑面是非整格方块或大环不可建/超限高，应碎裂为掉落物。
    Break,
}

fn can_overwrite(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    id == AIR || reg.is_liquid(id)
}

fn check_landing(
    body: &FallingBody,
    anchor: [i32; 3],
    space: &Space,
    grid: &Grid,
    reg: &dyn BlockRegistry,
) -> LandingCheck {
    let mut planned = BTreeSet::new();
    for cell in &body.cells {
        let raw = [
            anchor[0] + cell.offset[0],
            anchor[1] + cell.offset[1],
            anchor[2] + cell.offset[2],
        ];
        let pos = space.normalize(block_pos(raw));
        if let Grid::Ring(shape) = grid {
            if shape.check_place(to_ring_cell(pos)) != PlaceCheck::Allowed {
                return LandingCheck::Break;
            }
        }
        let existing = space.get(pos);
        if !can_overwrite(reg, existing) {
            if is_full_support_at(space, grid, reg, pos) {
                return LandingCheck::BlockedByFullSolid;
            }
            return LandingCheck::Break;
        }
        planned.insert(pos);
    }

    // 检查直接承托面：若下落体压在非整格实心方块（如半砖、台阶）上，则按统一规则碎裂成掉落物。
    if let Some(n) = body.last_normal {
        let behind = [-n[0], -n[1], -n[2]];
        for &pos in &planned {
            let under = space.normalize(pos.offset(behind));
            if planned.contains(&under) {
                continue;
            }
            if is_solid_at(space, grid, reg, under) && !is_full_support_at(space, grid, reg, under)
            {
                return LandingCheck::Break;
            }
        }
    }

    LandingCheck::Clear
}

/// 尝试将已停稳的下落体原子写回宿主空间；返回 `true` 表示该下落体已完成生命周期应移除。
pub(crate) fn try_settle(
    body: &mut FallingBody,
    space: &mut Space,
    grid: &Grid,
    reg: &dyn BlockRegistry,
    queue: &mut SpaceQueue,
    outcome: &mut StepOutcome,
) -> bool {
    let base = [
        body.pos[0].round() as i32,
        body.pos[1].round() as i32,
        body.pos[2].round() as i32,
    ];
    let try_anchors: Vec<[i32; 3]> = match body.last_normal {
        Some(n) => vec![base, [base[0] + n[0], base[1] + n[1], base[2] + n[2]]],
        None => vec![base],
    };

    for (idx, anchor) in try_anchors.into_iter().enumerate() {
        match check_landing(body, anchor, space, grid, reg) {
            LandingCheck::Clear => {
                let mut written = Vec::with_capacity(body.cells.len());
                for cell in &body.cells {
                    let raw = [
                        anchor[0] + cell.offset[0],
                        anchor[1] + cell.offset[1],
                        anchor[2] + cell.offset[2],
                    ];
                    let pos = space.normalize(block_pos(raw));
                    space.set(pos, cell.block);
                    queue.dormant.insert(pos);
                    queue.notice(Some(space), pos);
                    written.push((pos, cell.block));
                }
                outcome.settled.push(SettledBlock {
                    host: body.host,
                    body_id: body.id,
                    cells: written,
                });
                return true;
            }
            LandingCheck::BlockedByFullSolid => {
                if idx == 0 && body.last_normal.is_some() {
                    continue;
                }
                // 另一块沙刚好占住了落点：沿支撑法线退回 1 格并重置停稳计数，避免错误碎裂。
                if let Some(n) = body.last_normal {
                    for i in 0..3 {
                        body.pos[i] = f64::from(base[i] + n[i]);
                    }
                    body.pos = grid.unwind(body.pos);
                }
                body.rest_steps = 0;
                return false;
            }
            LandingCheck::Break => {
                emit_broken(body, base, space, outcome);
                return true;
            }
        }
    }

    body.rest_steps = 0;
    false
}

fn emit_broken(body: &FallingBody, anchor: [i32; 3], space: &Space, outcome: &mut StepOutcome) {
    for cell in &body.cells {
        let raw = [
            anchor[0] + cell.offset[0],
            anchor[1] + cell.offset[1],
            anchor[2] + cell.offset[2],
        ];
        let pos = space.normalize(block_pos(raw));
        outcome.broken.push(BrokenBlock {
            host: body.host,
            at: [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5],
            cell: pos,
            block: cell.block,
        });
    }
}

/// 将下落体经 `mw_physics::leave_frame` 精确换算到外层世界，构造 [`ExitedBody`]。
pub(crate) fn build_exited(body: &FallingBody, placed: &Placed) -> ExitedBody {
    ExitedBody {
        host: body.host,
        body_id: body.id,
        pose: body.world_pose(placed),
        cells: body.cells.clone(),
    }
}
