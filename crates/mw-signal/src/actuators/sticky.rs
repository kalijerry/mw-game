//! 粘液块/蜂蜜块六向粘附规则与活塞推拉图规划。
//!
//! 所有状态与函数均为纯确定性，仅使用 64 位 [`Cell`] 坐标，不依赖墙钟、线程或 `unsafe`。
//! 粘液块与蜂蜜块彼此互不粘连；普通可移动方块被粘附后随动，但不会继续向其邻格传播粘性。

use super::{step_cell, PistonAction, PistonMove, PistonPlan, PistonReject, PISTON_PUSH_LIMIT};
use crate::{Cell, FACES};
use std::collections::{BTreeSet, VecDeque};

/// 方块的粘附属性，决定是否向六邻格传播推拉粘性。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StickyKind {
    /// 非粘性方块：可被带动，但自身不粘附邻格。
    #[default]
    None,
    /// 粘液块：粘附可移动的非蜂蜜块。
    Slime,
    /// 蜂蜜块：粘附可移动的非粘液块。
    Honey,
}

impl StickyKind {
    /// 当本方块为粘性方块时，判断其是否会与 `other` 粘连。
    #[inline]
    pub const fn sticks_to(self, other: Self) -> bool {
        match self {
            Self::None => false,
            Self::Slime => !matches!(other, Self::Honey),
            Self::Honey => !matches!(other, Self::Slime),
        }
    }
}

/// 沿 `move_dir` 计算从 `start` 出发的连通推动集合。
fn collect_group(
    origin: Cell,
    start: Cell,
    move_dir: Cell,
    query_block: &impl Fn(Cell) -> Option<u32>,
    is_movable: &impl Fn(u32) -> bool,
    sticky_kind: &impl Fn(u32) -> StickyKind,
) -> Result<Vec<(Cell, u32)>, PistonReject> {
    let Some(start_id) = query_block(start) else {
        return Ok(Vec::new());
    };
    if !is_movable(start_id) {
        return Err(PistonReject::ImmovableBlock {
            cell: start,
            block_id: start_id,
        });
    }

    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    let mut collected = Vec::new();
    visited.insert(start);
    queue.push_back((start, start_id));

    while let Some((cell, block_id)) = queue.pop_front() {
        collected.push((cell, block_id));

        let fwd = step_cell(cell, move_dir);
        if fwd == origin {
            return Err(PistonReject::ImmovableBlock {
                cell: fwd,
                block_id: query_block(fwd).unwrap_or(0),
            });
        }
        if let Some(fwd_id) = query_block(fwd) {
            if !is_movable(fwd_id) {
                return Err(PistonReject::ImmovableBlock {
                    cell: fwd,
                    block_id: fwd_id,
                });
            }
            if visited.insert(fwd) {
                if visited.len() > PISTON_PUSH_LIMIT {
                    return Err(PistonReject::PushLimitExceeded {
                        count: visited.len(),
                    });
                }
                queue.push_back((fwd, fwd_id));
            }
        }

        let self_sticky = sticky_kind(block_id);
        if self_sticky == StickyKind::None {
            continue;
        }
        for &nb_dir in &FACES {
            let nb = step_cell(cell, nb_dir);
            if nb == origin {
                continue;
            }
            let Some(nb_id) = query_block(nb) else {
                continue;
            };
            if !is_movable(nb_id) || !self_sticky.sticks_to(sticky_kind(nb_id)) {
                continue;
            }
            if visited.insert(nb) {
                if visited.len() > PISTON_PUSH_LIMIT {
                    return Err(PistonReject::PushLimitExceeded {
                        count: visited.len(),
                    });
                }
                queue.push_back((nb, nb_id));
            }
        }
    }

    // 按相对 origin 沿 move_dir 的投影降序排序，再按 64 位坐标升序保证严格确定性。
    let proj = |c: Cell| -> i128 {
        let dx = i128::from(c[0]) - i128::from(origin[0]);
        let dy = i128::from(c[1]) - i128::from(origin[1]);
        let dz = i128::from(c[2]) - i128::from(origin[2]);
        dx * i128::from(move_dir[0]) + dy * i128::from(move_dir[1]) + dz * i128::from(move_dir[2])
    };
    collected.sort_unstable_by(|&(a, _), &(b, _)| proj(b).cmp(&proj(a)).then_with(|| a.cmp(&b)));
    Ok(collected)
}

/// 规划支持粘液/蜂蜜粘附块的活塞推拉原子清单。
///
/// - 伸出时从 `origin + dir` 做六向粘附扩展并沿 `dir` 推导前向推挤，总格数不得超过 [`PISTON_PUSH_LIMIT`]。
/// - 粘性收回时仅在活塞头原格为空时从 `origin + 2*dir` 沿 `-dir` 拉回；若被不可拉回方块阻挡或超限，
///   仍返回空的收回计划以便活塞头安全收回，不丢块、不越界。
/// - 顺序按沿移动方向从远及近、再按坐标升序排列，不受查询顺序影响。
#[allow(clippy::too_many_arguments)]
pub fn plan_sticky_piston_push(
    origin: Cell,
    face: usize,
    sticky: bool,
    powered: bool,
    extended: bool,
    query_block: impl Fn(Cell) -> Option<u32>,
    is_movable: impl Fn(u32) -> bool,
    sticky_kind: impl Fn(u32) -> StickyKind,
) -> Result<Option<PistonPlan>, PistonReject> {
    let Some(&dir) = FACES.get(face) else {
        return Err(PistonReject::InvalidDirection);
    };
    if powered == extended {
        return Ok(None);
    }

    let head = step_cell(origin, dir);
    if powered {
        let group = collect_group(origin, head, dir, &query_block, &is_movable, &sticky_kind)?;
        let moves = group
            .into_iter()
            .map(|(from, block_id)| PistonMove {
                from,
                to: step_cell(from, dir),
                block_id,
            })
            .collect();
        return Ok(Some(PistonPlan {
            action: PistonAction::Extend,
            sticky,
            moves,
        }));
    }

    let mut moves = Vec::new();
    if sticky && query_block(head).is_none() {
        let pull_from = step_cell(head, dir);
        let pull_dir = [-dir[0], -dir[1], -dir[2]];
        if let Ok(group) = collect_group(
            origin,
            pull_from,
            pull_dir,
            &query_block,
            &is_movable,
            &sticky_kind,
        ) {
            moves = group
                .into_iter()
                .map(|(from, block_id)| PistonMove {
                    from,
                    to: step_cell(from, pull_dir),
                    block_id,
                })
                .collect();
        }
    }
    Ok(Some(PistonPlan {
        action: PistonAction::Retract,
        sticky,
        moves,
    }))
}
