//! 版面：算出每件摆在哪、按什么顺序摆。照版面搭和拆见 [`super::place`]。
//!
//! 版面（俯视，北在上）：机器排在 z=0，中间是流体管；管里默认从坐标小的一端流向大的一端，
//! 所以源头在西头。电力机器往南单独接一列电，列和列不挨着，各档机器互不过压。
//! 要经变压器升压的线，机器隔三节管子，每列低压端并三台发电机。
//! 主线上要进两种流体的级，第二种各走一条 z=-2 的支线（电往北接），从北面接进那台机器；
//! 二级支线从一级末级的东面接入。不同支线要错开，主线上那一段就多接几节管。
//! 占好几格的机器按占格错开，电接在整件背后。
//! 蒸汽时代的机器往往占好几格，正面朝北摆开，传动和锅炉都在南面背后，见 [`super::drive`]。

use super::nested::edge;
use super::spacing::{bulge, make_room, spread};
use super::{drive, Plan, Stage, SHORE_PUMP};
use crate::bot::Bot;
use mw_world::{BlockRegistry, Body};

/// 作弊开局才有的电源。
pub(super) const FREE_SOURCE: &str = "creative_source";
pub(super) const INLET_COVER: &str = "cover_pump_t0";

/// 要摆的一件：物品键和相对西头机器主格的位置。
pub(super) type Piece = (String, [i32; 3]);

/// 支线接入上一级的两端。坐标相对整条线的原点。
#[derive(Clone, Copy)]
pub(super) struct Link {
    /// 支线末级从第几个输出罐出，从 1 起。
    pub(super) outlet: u8,
    pub(super) source: [i32; 3],
    pub(super) target: [i32; 3],
    pub(super) west: bool,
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
    /// 接支线时，最后几件是各支线的那节管：摆它之前先在两头的机器上贴泵件指定罐号。
    pub(super) links: Vec<Link>,
    /// 通用版面的贴泵操作：摆 `cell` 前在 `machine` 指定面贴泵。
    pub(super) covers: Vec<super::route::CoverOp>,
    /// 支线内部要抽第二个罐的管：管的位置、罐号和是否向西流。
    pub(super) taps: Vec<([i32; 3], u8, bool)>,
    /// 反向流体管及箭头指向面序号（0..=5）。
    pub(super) arrows: Vec<([i32; 3], u8)>,
    /// 通火炬的立管：管的位置和它抽机器的第几个输出罐。
    pub(super) vents: Vec<([i32; 3], u8)>,
    /// 机器主格与其创造电源格的对应表（通用反应炉版面用）。
    pub(super) sources: Vec<([i32; 3], [i32; 3])>,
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
    pub(super) fn column(&self, machine: &str, south: i32) -> Vec<(&'static str, i32, i32)> {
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
        if self.reactor_fits(line) {
            return self.reactor_layout(line);
        }
        if self.free(FREE_SOURCE) == 0 && self.steam_fits(line) {
            return self.steam_layout(line);
        }
        let mut pieces = Vec::new();
        let mut homes = Vec::new();
        let mut vents = Vec::new();
        let mut arrows = Vec::new();
        // 两侧要摆发电机时机器隔开三格，免得两列电网连上。
        let beside = line.side_stages();
        let mut stages = beside.chain(&line.main);
        let high = stages.any(|s| crate::power::station_tier(&s.machine) >= 3);
        let boosted = high && self.free(FREE_SOURCE) == 0;
        let gap = if boosted { 4 } else { 2 };
        let shapes: Vec<_> = line
            .main
            .iter()
            .map(|s| self.footprint(&s.machine))
            .collect();
        let mut xs = spread(&shapes, gap);
        let stages = line.side_stages();
        let bodies: Vec<_> = stages.map(|s| self.footprint(&s.machine)).collect();
        let (wide, deep) = bulge(&bodies);
        let northmost = shapes.iter().map(|s| edge(s, 2, -1)).min().unwrap_or(0);
        let north = northmost - 2 - deep;
        let step = gap + wide;
        let spans: Vec<_> = line
            .sides
            .iter()
            .map(|s| {
                let east = s
                    .nested
                    .as_ref()
                    .map_or(0, |s| s.stages.len() as i32 * step);
                (s.join, s.stages.len(), east)
            })
            .collect();
        let rows = make_room(&mut xs, &spans, step);
        let mut joins = Vec::new();
        for (side, row) in line.sides.iter().zip(&rows) {
            let x = xs[side.join];
            let end = self.footprint(&side.stages.last().expect("支线有末级").machine);
            if let Some(child) = &side.nested {
                let west: Vec<_> = (1..=child.stages.len())
                    .rev()
                    .map(|i| x + step * i as i32)
                    .collect();
                self.row(
                    &child.stages,
                    (&west, north, -1, true),
                    &mut pieces,
                    &mut homes,
                    &mut arrows,
                );
                self.flares(&child.stages, &west, north, &mut pieces, &mut vents);
                let source = self.footprint(&child.stages.last().expect("二级支线有末级").machine);
                joins.push(Link {
                    outlet: child.outlet,
                    source: [x + step + edge(&source, 0, -1), 0, north],
                    target: [x + edge(&end, 0, 1), 0, north],
                    west: true,
                });
            }
            self.row(
                &side.stages,
                (row, north, -1, false),
                &mut pieces,
                &mut homes,
                &mut arrows,
            );
            self.flares(&side.stages, row, north, &mut pieces, &mut vents);
            joins.push(Link {
                outlet: side.outlet,
                source: [x, 0, north + edge(&end, 2, 1)],
                target: [x, 0, edge(&shapes[side.join], 2, -1)],
                west: false,
            });
        }
        let beside = pieces.len();
        self.row(
            &line.main,
            (&xs, 0, 1, false),
            &mut pieces,
            &mut homes,
            &mut arrows,
        );
        self.flares(&line.main, &xs, 0, &mut pieces, &mut vents);
        // 支线有整机时挡着主线整机北面摆件时站的地方：主线先摆，支线后摆。
        if bodies.iter().any(|c| c.len() > 1) && shapes.iter().any(|c| c.len() > 1) {
            pieces.rotate_left(beside);
        }
        let mut bulk = Vec::new();
        let placed = bodies.iter().chain(&shapes);
        for (cells, home) in placed.zip(&homes) {
            let others = cells.iter().filter(|&&c| c != [0, 0, 0]);
            bulk.extend(others.map(|c| [home[0] + c[0], c[1], home[2] + c[2]]));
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
            vents,
            taps: Vec::new(),
            arrows,
            links: Vec::new(),
            covers: Vec::new(),
            sources: Vec::new(),
            boosted,
        };
        plan.pumps_last();
        plan.join(joins);
        plan
    }

    /// 蒸汽带得动：档位够低；支线至多一条，而且都是单格机器。
    fn steam_fits(&self, line: &Plan) -> bool {
        let single = |s: &Stage| self.footprint(&s.machine).len() == 1;
        line.sides.len() <= 1
            && drive::fits(&line.main)
            && line.sides.iter().all(|s| {
                s.nested.is_none() && drive::fits(&s.stages) && s.stages.iter().all(single)
            })
    }

    fn steam_layout(&self, line: &Plan) -> Layout {
        let shapes = line.main.iter().map(|s| self.footprint(&s.machine));
        let shapes: Vec<_> = shapes.collect();
        let mut plan = drive::layout(&line.main, &shapes);
        let joins: Vec<i32> = line.sides.iter().map(|s| plan.homes[s.join][0]).collect();
        for (side, &x) in line.sides.iter().zip(&joins) {
            drive::branch(&mut plan, &side.stages, x);
        }
        plan.pumps_last();
        plan.join(line.sides.iter().zip(joins).map(|(side, x)| Link {
            outlet: side.outlet,
            source: [x, 0, -2],
            target: [x, 0, 0],
            west: false,
        }));
        plan
    }

    /// 要接火炬的机器：顶上立一节管，火炬贴在管子侧面。
    /// 支线的火炬朝北、主线的朝南，两排挨着时互不相贴。
    pub(super) fn flares(
        &self,
        line: &[Stage],
        xs: &[i32],
        z: i32,
        pieces: &mut Vec<Piece>,
        vents: &mut Vec<([i32; 3], u8)>,
    ) {
        for (stage, &x) in line.iter().zip(xs) {
            let Some(outlet) = stage.vent else {
                continue;
            };
            let cells = self.footprint(&stage.machine);
            let above = cells.iter().filter(|c| c[0] == 0 && c[2] == 0);
            let y = above.map(|c| c[1]).max().unwrap_or(0) + 1;
            // 火炬先摆：贴着细管点不准，垫块整方块贴着它摆，再换成管子。
            let side = if z < 0 { -1 } else { 1 };
            pieces.push((super::vent::FLARE.to_owned(), [x, y, z + side]));
            pieces.push(("fluid_pipe".to_owned(), [x, y, z]));
            vents.push(([x, y, z], outlet));
        }
    }
}

impl Layout {
    /// 取水机脚下是水，得靠旁边已经摆好的东西点上去，所以放到最后。
    pub(super) fn pumps_last(&mut self) {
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
