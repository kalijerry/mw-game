//! 绊线钩与绊线规则：直线配对检测（上限 40 格）与实体触发判定。

use mw_signal::{offset_cell_checked, Cell};
use std::collections::BTreeSet;

/// 单条绊线两只绊线钩之间的最大绊线格数。
pub const MAX_TRIPWIRE_LEN: usize = 40;

/// 绊线钩朝向对应的 `mw_signal::FACES` 下标（0北/-z，1东/+x，2南/+z，3西/-x）。
pub const fn hook_face(front: u8) -> usize {
    match front & 3 {
        0 => 5,
        1 => 0,
        2 => 4,
        _ => 1,
    }
}

/// 与 `front` 相反的水平朝向（0<->2, 1<->3）。
pub const fn opposite_front(front: u8) -> u8 {
    (front + 2) & 3
}

/// 从 `origin` 的一只绊线钩沿其朝向扫描至多 [`MAX_TRIPWIRE_LEN`] 格绊线，寻找相对的绊线钩。
///
/// 若成功配对，返回 `(对端钩坐标, 中间全部绊线坐标)`；否则返回 `None`。
pub fn scan_tripwire_line(
    origin: Cell,
    front: u8,
    is_wire: impl Fn(Cell) -> bool,
    hook_front_at: impl Fn(Cell) -> Option<u8>,
) -> Option<(Cell, Vec<Cell>)> {
    let face = hook_face(front);
    let want_opp = opposite_front(front);
    let mut cur = origin;
    let mut wires = Vec::new();
    for _ in 0..MAX_TRIPWIRE_LEN {
        let next = offset_cell_checked(cur, face)?;
        if is_wire(next) {
            wires.push(next);
            cur = next;
            continue;
        }
        if !wires.is_empty() && hook_front_at(next) == Some(want_opp) {
            return Some((next, wires));
        }
        return None;
    }
    // 第 40 格绊线之后必须紧接对端钩子。
    let end = offset_cell_checked(cur, face)?;
    if hook_front_at(end) == Some(want_opp) {
        Some((end, wires))
    } else {
        None
    }
}

/// 计算当前被实体触发的配对绊线钩集合与被踩中的绊线集合。
pub fn evaluate_tripwires(
    hooks: &[(Cell, u8)],
    is_wire: impl Fn(Cell) -> bool,
    hook_front_at: impl Fn(Cell) -> Option<u8>,
    entities: &BTreeSet<Cell>,
) -> (BTreeSet<Cell>, BTreeSet<Cell>) {
    let mut active_hooks = BTreeSet::new();
    let mut active_wires = BTreeSet::new();
    if entities.is_empty() || hooks.is_empty() {
        return (active_hooks, active_wires);
    }
    for &(origin, front) in hooks {
        let Some((other, wires)) = scan_tripwire_line(origin, front, &is_wire, &hook_front_at)
        else {
            continue;
        };
        let triggered = wires.iter().any(|w| entities.contains(w));
        if triggered {
            active_hooks.insert(origin);
            active_hooks.insert(other);
            active_wires.extend(wires.into_iter().filter(|w| entities.contains(w)));
        }
    }
    (active_hooks, active_wires)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_up_to_40_blocks_and_rejects_41() {
        let make_test = |len: i64| {
            let start = [0, 0, 0];
            let end = [len + 1, 0, 0];
            let wires: BTreeSet<Cell> = (1..=len).map(|x| [x, 0, 0]).collect();
            let hook_at = |c: Cell| {
                if c == start {
                    Some(1)
                } else if c == end {
                    Some(3)
                } else {
                    None
                }
            };
            scan_tripwire_line(start, 1, |c| wires.contains(&c), hook_at)
        };
        let ok = make_test(40).expect("40 blocks should pair");
        assert_eq!(ok.0, [41, 0, 0]);
        assert_eq!(ok.1.len(), 40);
        assert!(make_test(41).is_none());
    }

    #[test]
    fn triggers_both_hooks_when_entity_touches_wire() {
        let hooks = [([0, 0, 0], 1), ([4, 0, 0], 3)];
        let wires: BTreeSet<Cell> = [[1, 0, 0], [2, 0, 0], [3, 0, 0]].into();
        let hook_at = |c: Cell| hooks.iter().find(|h| h.0 == c).map(|h| h.1);
        let entities: BTreeSet<Cell> = [[2, 0, 0]].into();
        let (ah, aw) = evaluate_tripwires(&hooks, |c| wires.contains(&c), hook_at, &entities);
        assert_eq!(ah, [[0, 0, 0], [4, 0, 0]].into());
        assert_eq!(aw, [[2, 0, 0]].into());
    }
}
