//! 从 `domain` 拆出：`door_clears`、`partner_clears`、`check_door` 等。

use super::*;

/// 本局登记了的两格高门：木门和铁门。
pub(super) fn all_doors(view: &dyn TerrainRead) -> impl Iterator<Item = Doors> {
    let iron = || {
        let [lc, uc, lo, uo] = IRON_DOOR.map(|name| view.block_id(name));
        Some(Doors {
            lc: lc?,
            uc: uc?,
            lo: lo?,
            uo: uo?,
        })
    };
    doors(view).into_iter().chain(iron())
}

/// 拆掉 `pos` 上的 `cur` 时门的另一半要一起清空。
pub(super) fn door_clears(
    view: &dyn TerrainRead,
    pos: BlockPos,
    cur: BlockId,
) -> Result<Option<(BlockPos, BlockId)>, Reject> {
    let Some(d) = all_doors(view).find(|d| [d.lc, d.uc, d.lo, d.uo].contains(&cur)) else {
        return Ok(None);
    };
    let (p, want) = if cur == d.lc || cur == d.lo {
        (above(pos)?, if cur == d.lc { d.uc } else { d.uo })
    } else if cur == d.uc || cur == d.uo {
        (below(pos)?, if cur == d.uc { d.lc } else { d.lo })
    } else {
        return Ok(None);
    };
    Ok((view.block(p) == Some(want)).then_some((p, AIR)))
}

/// 两格的方块（门、床）有一半没了时，另一半要清空的格。`cur` 是没掉的那一半原来的方块。
///
/// 给不经 [`Intent`] 的拆除用（失去支撑）：调用方自己把这些格并进同一批改动。
pub fn partner_clears(
    view: &dyn TerrainRead,
    pos: BlockPos,
    cur: BlockId,
) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    let mut sets = bed::clears(view, pos, cur)?;
    sets.extend(door_clears(view, pos, cur)?);
    Ok(sets)
}

pub(super) fn check_door(
    view: &dyn TerrainRead,
    lower: BlockPos,
) -> Result<Vec<(BlockPos, BlockId)>, Reject> {
    let d = doors(view).ok_or(Reject::Invalid("木门方块未登记"))?;
    let low = loaded(view, lower)?;
    let up_pos = above(lower)?;
    let up = loaded(view, up_pos)?;
    let (new_low, new_up) = match (low, up) {
        (l, u) if l == d.lc && u == d.uc => (d.lo, d.uo),
        (l, u) if l == d.lo && u == d.uo => (d.lc, d.uc),
        _ => return Err(Reject::Missing),
    };
    Ok(vec![(lower, new_low), (up_pos, new_up)])
}

impl Domain for TerrainDomain {
    const ID: &'static str = TERRAIN_ID;
    type Intent = Intent;
    type Plan = TerrainPlan;
    type View = dyn TerrainRead;
    type Stage = TerrainStage;

    fn check(view: &dyn TerrainRead, intent: &Intent) -> Result<Checked<TerrainPlan>, Reject> {
        match *intent {
            Intent::Place { pos, block, expect } => {
                expect_rev(view, pos, expect)?;
                finish(view, check_place(view, pos, block)?)
            }
            Intent::Stack {
                pos,
                face,
                block,
                expect,
            } => {
                expect_rev(view, pos, expect)?;
                loaded(view, pos)?;
                let full = view
                    .stacked(pos, face, block)
                    .ok_or(Reject::Invalid("这里叠不上"))?;
                finish(view, vec![(pos, full)])
            }
            Intent::Remove { pos, expect } => {
                expect_rev(view, pos, expect)?;
                finish(view, check_remove(view, pos)?)
            }
            Intent::Turn { pos, block, expect } => {
                expect_rev(view, pos, expect)?;
                finish(view, body::turn(view, pos, block)?)
            }
            Intent::DoorToggle { lower, expect } => {
                expect_rev(view, lower, expect)?;
                finish(view, check_door(view, lower)?)
            }
        }
    }

    fn apply(
        view: &dyn TerrainRead,
        stage: &mut TerrainStage,
        plan: &TerrainPlan,
    ) -> Result<(), Reject> {
        // 区块须仍然加载；内容以计划为准，绝对写入后写覆盖先写。
        for (pos, _) in &plan.sets {
            loaded(view, *pos)?;
        }
        for (pos, block) in &plan.sets {
            stage.set(*pos, *block);
        }
        Ok(())
    }
}
