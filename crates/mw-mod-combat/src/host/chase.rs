//! 敌怪追击的贴墙水平净空与迈步解析：保证 `±half_width_mm` 身体不探入墙体，
//! 遇墙贴面滑动或交由 `detour` 绕行，同时保留一步踏上单格台阶与低台面的能力。

use super::data::MOB_SPEC;
use super::ground::{standable_mm, Ground};
use super::idle::detour;
use mw_combat::sweep_horizontal;
use mw_runtime::{coord, ActorPose, Coord};

fn cell_open(g: &dyn Ground, pos: [Coord; 3]) -> bool {
    g.cell(pos).is_some_and(|c| !c.solid && !c.liquid)
}

/// 身体水平占格 `±half_width_mm` 在 `pos_mm` 是否无墙体、悬挑顶板与液体阻挡。
///
/// 脚底同层允许出现上方两格畅通的可攀单格台阶。
fn wall_clear(g: &dyn Ground, pos_mm: [Coord; 3]) -> bool {
    let hw = coord(MOB_SPEC.half_width_mm);
    let feet = i64::from(pos_mm[1]);
    let y0 = pos_mm[1].div_euclid(1_000);
    let x0 = (pos_mm[0] - hw).div_euclid(1_000);
    let x1 = (pos_mm[0] + hw - 1).div_euclid(1_000);
    let z0 = (pos_mm[2] - hw).div_euclid(1_000);
    let z1 = (pos_mm[2] + hw - 1).div_euclid(1_000);
    for x in x0..=x1 {
        for z in z0..=z1 {
            let Some(low) = g.cell([x, y0, z]) else {
                return false;
            };
            if low.liquid || !cell_open(g, [x, y0 + 1, z]) {
                return false;
            }
            let low_blocks = low.solid && i64::from(y0) * 1_000 + i64::from(low.top_mm) > feet;
            if low_blocks && !cell_open(g, [x, y0 + 2, z]) {
                return false;
            }
        }
    }
    true
}

/// 严格检查完整身体盒 `[pos - hw, pos + hw) × [pos_y, pos_y + height)` 不与任何实心或液体重叠。
fn body_fits(g: &dyn Ground, pos_mm: [Coord; 3]) -> bool {
    let hw = coord(MOB_SPEC.half_width_mm);
    let feet = i64::from(pos_mm[1]);
    let x0 = (pos_mm[0] - hw).div_euclid(1_000);
    let x1 = (pos_mm[0] + hw - 1).div_euclid(1_000);
    let y0 = pos_mm[1].div_euclid(1_000);
    let y1 = (pos_mm[1] + coord(MOB_SPEC.height_mm) - 1).div_euclid(1_000);
    let z0 = (pos_mm[2] - hw).div_euclid(1_000);
    let z1 = (pos_mm[2] + hw - 1).div_euclid(1_000);
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let Some(cell) = g.cell([x, y, z]) else {
                    return false;
                };
                if cell.liquid {
                    return false;
                }
                if cell.solid && i64::from(y) * 1_000 + i64::from(cell.top_mm) > feet {
                    return false;
                }
            }
        }
    }
    true
}

/// 解析追击中的一步水平位移，避免将 `±half_width_mm` 身体探入相邻墙体。
pub(super) fn chase_step(
    g: &dyn Ground,
    pose: &ActorPose,
    move_x: i32,
    move_z: i32,
    yaw: i32,
    step: i64,
) -> ActorPose {
    let cur_y = pose.pos_mm[1].div_euclid(1_000);
    let nx = pose.pos_mm[0].saturating_add(coord(move_x));
    let nz = pose.pos_mm[2].saturating_add(coord(move_z));
    if let Some(ground_mm) =
        standable_mm(g, nx.div_euclid(1_000), nz.div_euclid(1_000), cur_y + 1, 3)
    {
        let landed_y = ground_mm.max(pose.pos_mm[1]);
        let candidate = [nx, landed_y, nz];
        let clear = if landed_y > pose.pos_mm[1] {
            body_fits(g, candidate)
        } else {
            wall_clear(g, candidate)
        };
        if clear {
            return ActorPose {
                pos_mm: candidate,
                vel_mm_s: [0; 3],
                yaw_mdeg: yaw,
            };
        }
    }
    // 直走会碰墙或悬崖：先沿可通行分轴贴墙滑动，滑不动再交由绕行逻辑。
    let tops = |c: [Coord; 3]| g.cell(c).map(|cell| cell.blocks_mm());
    let swept = sweep_horizontal(
        pose.pos_mm,
        i64::from(move_x),
        i64::from(move_z),
        MOB_SPEC.half_width_mm,
        MOB_SPEC.height_mm,
        tops,
    );
    if (swept[0] != pose.pos_mm[0] || swept[2] != pose.pos_mm[2]) && wall_clear(g, swept) {
        if let Some(ground_mm) = standable_mm(
            g,
            swept[0].div_euclid(1_000),
            swept[2].div_euclid(1_000),
            cur_y + 1,
            3,
        ) {
            return ActorPose {
                pos_mm: [swept[0], ground_mm.max(pose.pos_mm[1]), swept[2]],
                vel_mm_s: [0; 3],
                yaw_mdeg: yaw,
            };
        }
    }
    detour(g, pose, yaw, step).unwrap_or(ActorPose {
        yaw_mdeg: yaw,
        ..*pose
    })
}
