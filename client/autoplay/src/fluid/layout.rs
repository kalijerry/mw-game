//! 版面：算出每件摆在哪、按什么顺序摆。照版面搭和拆见 [`super::place`]。
//!
//! 版面（俯视，北在上）：机器排在 z=0，中间是流体管；管里默认从坐标小的一端流向大的一端，
//! 所以源头在西头。电力机器往南单独接一列电，列和列不挨着，各档机器互不过压。
//! 要经变压器升压的线，机器隔三节管子，每列低压端并三台发电机。
//! 主线上有一级要进两种流体时，第二种走 z=-2 的支线（电往北接），从北面接进那台机器。
//! 占好几格的机器按占格错开，电接在整件背后。
//! 蒸汽时代的机器往往占好几格，正面朝北摆开，传动和锅炉都在南面背后，见 [`super::drive`]。

use super::{drive, Plan, Stage, SHORE_PUMP};
use crate::bot::Bot;
use mw_world::{BlockRegistry, Body};

/// 作弊开局才有的电源。
pub(super) const FREE_SOURCE: &str = "creative_source";
pub(super) const INLET_COVER: &str = "cover_pump_t0";

/// 要摆的一件：物品键和相对西头机器主格的位置。
pub(super) type Piece = (String, [i32; 3]);

/// 支线接进主线的那节管两头的罐号。
#[derive(Clone, Copy)]
pub(super) struct Link {
    /// 支线末级从第几个输出罐出，从 1 起。
    pub(super) outlet: u8,
}

/// 一条线的版面。
pub(super) struct Layout {
    /// 按摆放顺序排。
    pub(super) pieces: Vec<Piece>,
    /// 线上每一级机器的主格，支线在前。
    pub(super) homes: Vec<[i32; 3]>,
    /// 蒸汽线的锅炉位置；电力线没有。
    pub(super) boiler: Option<[i32; 3]>,
    /// 整机在主格以外还要占的格子。
    pub(super) bulk: Vec<[i32; 3]>,
    /// 接支线时，最后一件是那节管：摆它之前先在两头的机器上贴泵件指定罐号。
    pub(super) link: Option<Link>,
    /// 经变压器升压的电力线：大件先摆、最后拆。
    pub(super) boosted: bool,
}

impl Bot {
    /// 这台机器朝北时占的格子（含主格）。
    pub(super) fn footprint(&self, machine: &str) -> Vec<[i32; 3]> {
        let block = self.items.id(machine);
        let block = block.and_then(|i| self.bindings().block_of(i));
        let mut out = vec![[0, 0, 0]];
        if let Some(Body::Home(cells)) = block.and_then(|b| self.game.registry().body(b)) {
            out.extend(cells.iter().map(|c| c.at));
        }
        out
    }

    /// 每台机器身后那一列电：物品、偏东几格、离机器几格。
    ///
    /// 一台发电机每秒 90，一步要料全给齐，三档配方动辄 160；变压器后面并三台，
    /// 顶满三档的 270。更高档的重配方还不够。
    fn column(&self, machine: &str, south: i32) -> Vec<(&'static str, i32, i32)> {
        use crate::power::{cable_for_tier, station_tier};
        if self.free(FREE_SOURCE) > 0 {
            let cable = cable_for_tier(station_tier(machine));
            return vec![(cable, 0, 1), (FREE_SOURCE, 0, 2)];
        }
        let plan = self.wire_plan(machine, [0, 0, south]);
        let mut out: Vec<_> = plan.iter().map(|l| (l.item, 0, l.step)).collect();
        if station_tier(machine) >= 3 {
            if let Some(engine) = plan.last() {
                out.extend([-1, 1].map(|x| (engine.item, x, engine.step - 1)));
            }
        }
        out
    }

    pub(super) fn layout(&self, line: &Plan) -> Layout {
        if line.side.is_empty() && self.free(FREE_SOURCE) == 0 && drive::fits(&line.main) {
            let shapes = line.main.iter().map(|s| self.footprint(&s.machine));
            let shapes: Vec<_> = shapes.collect();
            let mut plan = drive::layout(&line.main, &shapes);
            plan.pumps_last();
            return plan;
        }
        let mut pieces = Vec::new();
        let mut homes = Vec::new();
        // 两侧要摆发电机时机器隔开三格，免得两列电网连上。
        let mut stages = line.side.iter().chain(&line.main);
        let high = stages.any(|s| crate::power::station_tier(&s.machine) >= 3);
        let boosted = high && self.free(FREE_SOURCE) == 0;
        let gap = if boosted { 4 } else { 2 };
        let shapes: Vec<_> = line
            .main
            .iter()
            .map(|s| self.footprint(&s.machine))
            .collect();
        let xs = spread(&shapes, gap);
        // 支线末级正对着要两种进料的那台。
        let end = xs.get(line.join).copied().unwrap_or(0);
        let first = end - gap * (line.side.len() as i32 - 1);
        let side: Vec<_> = (0..line.side.len() as i32)
            .map(|i| first + gap * i)
            .collect();
        self.row(&line.side, (&side, -2, -1), &mut pieces, &mut homes);
        self.row(&line.main, (&xs, 0, 1), &mut pieces, &mut homes);
        let link = (!line.side.is_empty()).then_some(Link {
            outlet: line.side_outlet,
        });
        let mut bulk = Vec::new();
        for (cells, &x) in shapes.iter().zip(&xs) {
            let others = cells.iter().filter(|&&c| c != [0, 0, 0]);
            bulk.extend(others.map(|c| [x + c[0], c[1], c[2]]));
        }
        if boosted {
            // 大件先摆，离主线远的在前。
            pieces.sort_by_key(|p| (!is_big(&p.0), -p.1[2].abs()));
            for (item, d) in pieces.iter().filter(|p| is_big(&p.0)) {
                let cells = self.link_cells(item, [0, 0, d[2].signum()]);
                let rest = cells.into_iter().skip(1);
                bulk.extend(rest.map(|c| [d[0] + c[0], d[1] + c[1], d[2] + c[2]]));
            }
        }
        let mut plan = Layout {
            pieces,
            homes,
            boiler: None,
            bulk,
            link,
            boosted,
        };
        plan.pumps_last();
        if link.is_some() {
            plan.pieces.push(("fluid_pipe".to_owned(), [end, 0, -1]));
        }
        plan
    }

    /// 一排机器：按 `xs` 摆在第 `z` 行，中间接管，电往 `south`（1 南、-1 北）接。
    fn row(
        &self,
        line: &[Stage],
        (xs, z, south): (&[i32], i32, i32),
        pieces: &mut Vec<Piece>,
        homes: &mut Vec<[i32; 3]>,
    ) {
        let mut west = None;
        for (stage, &x) in line.iter().zip(xs) {
            let cells = self.footprint(&stage.machine);
            let span = |axis: usize| cells.iter().map(move |c| c[axis]);
            let at = [x, 0, z];
            if let Some(west) = west {
                let near = x + span(0).min().unwrap_or(0);
                let pipe = |x| ("fluid_pipe".to_owned(), [x, 0, z]);
                pieces.extend((west..near).rev().map(pipe));
            }
            west = Some(x + span(0).max().unwrap_or(0) + 1);
            pieces.push((stage.machine.clone(), at));
            homes.push(at);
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
    }
}

/// 主线各级主格的东西位置：西头在原点，相邻两台至少隔 `gap - 1` 节管。
fn spread(shapes: &[Vec<[i32; 3]>], gap: i32) -> Vec<i32> {
    let mut west = 0;
    let mut out = Vec::new();
    for (i, cells) in shapes.iter().enumerate() {
        let xs = cells.iter().map(|c| c[0]);
        let (min, max) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
        let x = if i == 0 { 0 } else { west - min };
        out.push(x);
        west = x + max + gap;
    }
    out
}

impl Layout {
    /// 取水机脚下是水，得靠旁边已经摆好的东西点上去，所以放到最后。
    fn pumps_last(&mut self) {
        self.pieces.sort_by_key(|p| p.0 == SHORE_PUMP);
    }

    /// 版面要占的全部格子。
    pub(super) fn cells(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        let pieces = self.pieces.iter().map(|p| p.1);
        pieces.chain(self.bulk.iter().copied())
    }
}

/// 占好几格的接线件。
pub(super) fn is_big(item: &str) -> bool {
    item.starts_with("transformer")
}
