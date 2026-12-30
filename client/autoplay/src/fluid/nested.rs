//! 电力线各排机器的摆放顺序和接管面。二级支线由东向西接入一级末级。

use super::layout::{Layout, Link, Piece};
use super::{Stage, SHORE_PUMP};
use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

const EAST_FACE: u8 = 0;
const WEST_FACE: u8 = 1;
const SOUTH_FACE: u8 = 4;
const NORTH_FACE: u8 = 5;
const SECOND_TANK: u8 = 2;

/// 沿接管方向找到正对主格、实际属于机器的最后一格。
pub(super) fn edge(shape: &[[i32; 3]], axis: usize, step: i32) -> i32 {
    shape
        .iter()
        .filter(|c| c[1] == 0 && c[2 - axis] == 0)
        .map(|c| c[axis] * step)
        .max()
        .unwrap_or(0)
        * step
}

impl Layout {
    /// 两端之间可以有多节管。贴泵用的最后一格留到其余管摆好之后。
    pub(super) fn join(&mut self, joins: impl IntoIterator<Item = Link>) {
        let add_pipe = |cell| ("fluid_pipe".to_owned(), cell);
        let mut ends = Vec::new();
        for link in joins {
            let [x, y, z] = link.target;
            let end = if link.west {
                let first = x + 1;
                self.pieces.extend(
                    (first + 1..link.source[0])
                        .rev()
                        .map(|x| add_pipe([x, y, z])),
                );
                self.arrows.push(([first, y, z], WEST_FACE));
                [first, y, z]
            } else {
                self.pieces
                    .extend((link.source[2] + 1..z - 1).map(|z| add_pipe([x, y, z])));
                [x, y, z - 1]
            };
            ends.push(add_pipe(end));
            self.links.push(link);
        }
        self.pieces.extend(ends);
    }
}

impl Bot {
    pub(super) fn branch_covers(&mut self, origin: BlockPos, link: Link) -> Result<(), Stuck> {
        let (input_face, output_face) = if link.west {
            (EAST_FACE, WEST_FACE)
        } else {
            (NORTH_FACE, SOUTH_FACE)
        };
        self.pump_cover(origin.offset(link.target), input_face, true, SECOND_TANK)?;
        if link.outlet > 1 {
            self.pump_cover(origin.offset(link.source), output_face, false, link.outlet)?;
        }
        Ok(())
    }

    pub(super) fn point_branch_pipes(
        &mut self,
        origin: BlockPos,
        arrows: &[([i32; 3], u8)],
    ) -> Result<(), Stuck> {
        for &(cell, face) in arrows {
            let at = origin.offset(cell);
            let spec = format!("arrow:{face}");
            self.face(at)
                .and_then(|()| self.configure(at, &spec))
                .map_err(|e| format!("设置支线管流向 {cell:?} ({spec})：{e}"))?;
        }
        Ok(())
    }

    /// 一排机器：按 `xs` 摆在第 `z` 行，中间接管，电往 `south`（1 南、-1 北）接。
    pub(super) fn row(
        &self,
        line: &[Stage],
        (xs, z, south, reverse): (&[i32], i32, i32, bool),
        pieces: &mut Vec<Piece>,
        homes: &mut Vec<[i32; 3]>,
        arrows: &mut Vec<([i32; 3], u8)>,
    ) {
        let mut west = None;
        let mut deferred = Vec::new();
        for i in 0..line.len() {
            let i = if reverse { line.len() - 1 - i } else { i };
            let (stage, x) = (&line[i], xs[i]);
            let cells = self.footprint(&stage.machine);
            let span = |axis: usize| cells.iter().map(move |c| c[axis]);
            let at = [x, 0, z];
            if let Some(west) = west {
                let near = x + edge(&cells, 0, -1);
                let pipe = |x| ("fluid_pipe".to_owned(), [x, 0, z]);
                let pipes = (west..near).rev().map(pipe);
                if reverse {
                    // 东边的机器是来源，要先摆好才能给它贴选择输出罐的泵件。
                    deferred.extend(pipes);
                    arrows.push(([west, 0, z], WEST_FACE));
                } else {
                    pieces.extend(pipes);
                }
            }
            west = Some(x + edge(&cells, 0, 1) + 1);
            pieces.push((stage.machine.clone(), at));
            if stage.machine != SHORE_PUMP {
                // 朝北摆的整件往南伸：南边这一列要让开它占的格。
                let behind = if south > 0 {
                    span(2).max().unwrap_or(0)
                } else {
                    0
                };
                for (key, dx, step) in self.column(&stage.machine, south) {
                    let z = z + south * (step + behind);
                    pieces.push((key.to_owned(), [x + dx, 0, z]));
                }
            }
        }
        pieces.extend(deferred);
        homes.extend(xs.iter().map(|&x| [x, 0, z]));
    }
}
