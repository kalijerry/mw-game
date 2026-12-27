//! 按实际占格排升压接线。三档起的变压器是占好几格的整机：朝向随放的人，朝向定了
//! 占哪几格才定，后面的电缆要从它占的最后一格再往外接。

use super::{is_transformer_name, wire_line_for};
use crate::bot::{Bot, Stuck};
use mw_world::body::turned;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body};

/// 接线方向，水平面上的单位向量。
pub(crate) type Dir = [i32; 3];

/// 接线里的一件和它离机器几格（大件记主格）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) item: &'static str,
    pub(crate) step: i32,
}

/// 朝 `dir` 看着摆下的整机正面对着自己，这是它的第几个朝向（0 北、1 东、2 南、3 西）。
fn turn_for(dir: Dir) -> u8 {
    match (dir[0], dir[2]) {
        (_, 1) => 0,
        (_, -1) => 2,
        (1, _) => 3,
        _ => 1,
    }
}

/// 朝 `dir` 摆下的整机沿这个方向、主格那一线上占几格。
fn depth(cells: &[[i32; 3]], dir: Dir) -> i32 {
    let side = [dir[2], 0, -dir[0]];
    let dot = |a: &[i32; 3], b: Dir| a[0] * b[0] + a[2] * b[2];
    let line = cells.iter().filter(|c| c[1] == 0 && dot(c, side) == 0);
    line.map(|c| dot(c, dir)).max().unwrap_or(0).max(0) + 1
}

/// 从机器往外逐件排开，`cells` 给出朝向定了以后每件占的格子（相对主格）。
fn spread(line: &[&'static str], dir: Dir, cells: impl Fn(&str) -> Vec<[i32; 3]>) -> Vec<Link> {
    let mut step = 1;
    line.iter()
        .map(|&item| {
            let link = Link { item, step };
            step += depth(&cells(item), dir);
            link
        })
        .collect()
}

impl Bot {
    /// `item` 朝 `dir` 摆下后占的格子，相对主格，含主格。
    pub(crate) fn link_cells(&self, item: &str, dir: Dir) -> Vec<[i32; 3]> {
        let mut out = vec![[0, 0, 0]];
        let registry = self.game.registry();
        let north = registry.lookup(&format!("base:{}", crate::rigs::strip_ns(item)));
        if let Some(Body::Home(cells)) = north.and_then(|b: BlockId| registry.body(b)) {
            let turn = turn_for(dir);
            out.extend(cells.iter().map(|c| turned(c.at, turn)));
        }
        out
    }

    /// 给 `station` 朝 `dir` 接电要摆哪些东西、各在第几格。
    pub(crate) fn wire_plan(&self, station: &str, dir: Dir) -> Vec<Link> {
        spread(&wire_line_for(station), dir, |item| {
            self.link_cells(item, dir)
        })
    }

    /// 五档起的变压器要控制柜和配套大件才通电。配套挨着它摆在两侧：
    /// 控制柜在一侧，大件在另一侧，返回各自的主格位置。
    pub(crate) fn companion_spots(
        &self,
        item: &str,
        at: BlockPos,
        dir: Dir,
    ) -> Vec<(&'static str, BlockPos)> {
        if !is_transformer_name(item) {
            return Vec::new();
        }
        let side = [dir[2], 0, -dir[0]];
        let span = |cells: Vec<[i32; 3]>| {
            let across = cells.iter().map(|c| c[0] * side[0] + c[2] * side[2]);
            let (low, high) = across.fold((0, 0), |(l, h), v| (l.min(v), h.max(v)));
            (low, high)
        };
        let (low, high) = span(self.link_cells(item, dir));
        let keys = crate::rigs::required_module_keys(item);
        keys.into_iter()
            .enumerate()
            .map(|(i, key)| {
                let (near, far) = span(self.link_cells(key, dir));
                let over = if i == 0 {
                    low - 1 - far
                } else {
                    high + 1 - near
                };
                (key, at.offset([side[0] * over, 0, side[2] * over]))
            })
            .collect()
    }

    /// 整机占的全部格子，含主格。
    pub(super) fn body_cells(&self, home: BlockPos) -> Vec<BlockPos> {
        let registry = self.game.registry();
        let block = self.game.block(home);
        let mut out = vec![home];
        if let Some(Body::Home(cells)) = block.and_then(|b| registry.body(b)) {
            out.extend(cells.iter().map(|c| home.offset(c.at)));
        }
        out
    }

    /// 摆接线里的一件。整机的朝向随放的人，所以先站到它背着 `dir` 的那一侧、同一线上。
    /// 那一线上不能先摆别的，否则挡住视线。
    pub(crate) fn place_link(&mut self, item: &str, at: BlockPos, dir: Dir) -> Result<(), Stuck> {
        if self.link_cells(item, dir).len() == 1 {
            return self.place_firmly(item, at);
        }
        let behind = move |_: &Bot, p: BlockPos| {
            let [x, z] = [dir[0], dir[2]].map(i64::from);
            let back = (at.x - p.x) * x + (at.z - p.z) * z;
            let off = (at.x - p.x) * z - (at.z - p.z) * x;
            off == 0 && (2..=3).contains(&back) && p.y == at.y
        };
        self.go(crate::path::mid(at), &behind)?;
        self.place_at(item, at)?;
        // 占的格子里有东西时服务端会撤回这次摆放，等回话到了再认。
        self.wait(1.0);
        match crate::rigs::strip_ns(self.name(at)) == item {
            true => Ok(()),
            false => Err(format!("{item} 摆下又没了，占的地方不够")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_follows_a_big_transformer_starts_past_its_last_cell() {
        // 宽二高三深二的整机，朝北时主格在东侧一列。
        let body = |turn: u8| {
            let cells = [[0, 0, 0], [-1, 0, 0], [0, 0, 1], [-1, 0, 1], [0, 1, 0]];
            cells.map(|c| turned(c, turn)).to_vec()
        };
        for dir in [[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0]] {
            let cells = |item: &str| match item {
                "xf" => body(turn_for(dir)),
                _ => vec![[0, 0, 0]],
            };
            let steps: Vec<_> = spread(&["hi", "xf", "lo", "gen"], dir, cells)
                .iter()
                .map(|l| l.step)
                .collect();
            assert_eq!(steps, [1, 2, 4, 5], "{dir:?}");
        }
    }
}
