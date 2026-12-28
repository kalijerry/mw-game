//! 只拆放一格时在附近确认载具没有断开，免得整辆走一遍。
use crate::cell::{Cell, Cell3, Part, DIRS};
use crate::grid::{step, Grid};
use std::collections::BTreeSet;

/// 绕路超过这么多格就不找了，交给整辆检查。
const NEARBY: usize = 256;

/// 改动前连成一整块时，改完是否肯定还连着。
///
/// `false` 只表示在附近确认不了，不等于断开了。`undo` 是改过的格子和原来的内容。
pub(super) fn still_whole(grid: &Grid, undo: &[(Cell3, Option<Cell>)]) -> bool {
    let &[(at, was)] = undo else {
        return false;
    };
    let cloth = |c: Option<&Cell>| c.is_some_and(|c| c.part == Part::Envelope);
    // 气囊布还能隔着棱相连，换掉或拿走它时不在这里判断。
    if cloth(was.as_ref()) && !cloth(grid.get(at)) {
        return false;
    }
    let mut near = DIRS.map(|d| step(at, d)).into_iter();
    if grid.get(at).is_some() {
        // 原来那里有东西时相连关系没变；新放的只要挨着一格就连上了。
        return was.is_some() || near.any(|n| grid.get(n).is_some());
    }
    let mut want: BTreeSet<Cell3> = near.filter(|&n| grid.get(n).is_some()).collect();
    let Some(start) = want.pop_first() else {
        return false;
    };
    let mut seen = BTreeSet::from([start]);
    let mut todo = std::collections::VecDeque::from([start]);
    while let Some(c) = todo.pop_front() {
        if want.is_empty() || seen.len() > NEARBY {
            break;
        }
        for n in DIRS.map(|d| step(c, d)) {
            if grid.get(n).is_some() && seen.insert(n) {
                want.remove(&n);
                todo.push_back(n);
            }
        }
    }
    want.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_claims_whole_when_it_is_not() {
        let mut state = 7u64;
        let mut roll = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) % n
        };
        let block = Cell::block(1.0, 1.0);
        let cloth = Cell::part(0.1, 1.0, Part::Envelope);
        let (mut sure, mut apart) = (0, 0);
        for _ in 0..20_000 {
            // 顺着已有的格子长出去，长出来的就是连着的。
            let mut grid = Grid::new();
            let mut cells = vec![[0, 0, 0]];
            grid.set(cells[0], block);
            for _ in 0..roll(30) {
                let from = cells[roll(cells.len() as u64) as usize];
                let at = step(from, DIRS[roll(6) as usize]);
                grid.set(at, if roll(4) == 0 { cloth } else { block });
                cells.push(at);
            }
            let from = cells[roll(cells.len() as u64) as usize];
            let at = step(from, DIRS[roll(6) as usize]);
            let to = [None, Some(block), Some(cloth)][roll(3) as usize];
            let was = grid.put(at, to);
            let whole = grid.is_whole();
            let said = still_whole(&grid, &[(at, was)]);
            assert!(!said || whole, "{at:?} {was:?} -> {to:?}");
            sure += usize::from(said);
            apart += usize::from(!whole);
        }
        assert!(sure > 1000 && apart > 100, "{sure} {apart}");
    }
}
