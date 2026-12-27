//! 版面和搭线：算出每件摆在哪，挑一块放得下的平地，按顺序摆好。
//!
//! 版面（俯视，北在上）：机器排在 z=0，中间是流体管；管里默认从坐标小的一端流向大的一端，
//! 所以源头在西头。电力机器往南单独接一列电，列和列不挨着，各档机器互不过压。
//! 蒸汽时代的机器往往占好几格，正面朝北摆开，传动和锅炉都在南面背后，见 [`super::drive`]。

use super::{drive, Stage, SHORE_PUMP};
use crate::bot::{Bot, Stuck};
use mw_world::{BlockPos, BlockRegistry, Body};

/// 找空地时离脚下最远几格。
const REACH: i32 = 12;
/// 作弊开局才有的电源。
pub(super) const FREE_SOURCE: &str = "creative_source";

/// 要摆的一件：物品键和相对西头机器主格的位置。
pub(super) type Piece = (String, [i32; 3]);

/// 一条线的版面。
pub(super) struct Layout {
    /// 按摆放顺序排。
    pub(super) pieces: Vec<Piece>,
    /// 线上每一级机器的主格。
    pub(super) homes: Vec<[i32; 3]>,
    /// 蒸汽线的锅炉位置；电力线没有。
    pub(super) boiler: Option<[i32; 3]>,
    /// 整机在主格以外还要占的格子。
    pub(super) bulk: Vec<[i32; 3]>,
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

    /// 每台机器身后那一列电，从贴着机器的那格往外数。
    fn column(&self, machine: &str) -> Vec<&'static str> {
        use crate::power::{cable_for_tier, station_tier, wire_line_for};
        if self.free(FREE_SOURCE) > 0 {
            return vec![cable_for_tier(station_tier(machine)), FREE_SOURCE];
        }
        wire_line_for(machine)
    }

    pub(super) fn layout(&self, line: &[Stage]) -> Layout {
        if self.free(FREE_SOURCE) == 0 && drive::fits(line) {
            let shapes: Vec<_> = line.iter().map(|s| self.footprint(&s.machine)).collect();
            let mut plan = drive::layout(line, &shapes);
            plan.pumps_last();
            return plan;
        }
        let mut pieces = Vec::new();
        let mut homes = Vec::new();
        for (x, stage) in (0..).step_by(2).zip(line) {
            if x > 0 {
                pieces.push(("fluid_pipe".to_owned(), [x - 1, 0, 0]));
            }
            pieces.push((stage.machine.clone(), [x, 0, 0]));
            homes.push([x, 0, 0]);
            if stage.machine != SHORE_PUMP {
                for (z, key) in (1..).zip(self.column(&stage.machine)) {
                    pieces.push((key.to_owned(), [x, 0, z]));
                }
            }
        }
        let mut plan = Layout {
            pieces,
            homes,
            boiler: None,
            bulk: Vec::new(),
        };
        plan.pumps_last();
        plan
    }

    /// 找地方把整条线摆下，返回西头机器的位置。
    pub(super) fn lay(&mut self, plan: &Layout, wet: bool) -> Result<BlockPos, Stuck> {
        let origin = if wet {
            // 水泵要装在地下水脉上：走过去，就在身边开线。
            self.go_to_wells(&[[2, 2]], self.seed)?;
            self.cell().offset([2, 0, 2])
        } else {
            self.flat_spot(plan)?
        };
        let cells: Vec<BlockPos> = plan.cells().map(|d| origin.offset(d)).collect();
        self.level(&cells)?;
        // 坑趁地上还空着先挖好，水临到摆取水机才倒：早倒的话，走路时会被随手垫上。
        for (_, d) in plan.pieces.iter().filter(|p| p.0 == SHORE_PUMP) {
            let pit = origin.offset(*d).offset([0, -1, 0]);
            self.dig_pit(pit).map_err(|e| format!("挖水坑：{e}"))?;
        }
        for (i, (item, d)) in plan.pieces.iter().enumerate() {
            let at = origin.offset(*d);
            let big = plan.homes.contains(d) && self.footprint(item).len() > 1;
            let pit = match item == SHORE_PUMP {
                true => self.water_pit(at.offset([0, -1, 0])),
                false => Ok(()),
            };
            // 倒完水先原地摆：一走动，水坑就可能被当成路垫上。
            let done = pit.and_then(|()| match big {
                true => self.place_facing_north(item, at),
                false if item == SHORE_PUMP => self.place_on_water(item, at),
                false => self.place_from_south(item, at),
            });
            if big && done.is_ok() {
                self.claim(origin, plan, true);
            }
            if let Err(e) = done {
                self.claim(origin, plan, false);
                self.tear_down(origin, &plan.pieces[..i])?;
                return Err(format!("搭流体线摆 {item}：{e}"));
            }
        }
        Ok(origin)
    }

    /// 整机主格以外的格也记成自己的：走路和清理时不许挖，挖掉一格整件就没了。
    pub(super) fn claim(&mut self, origin: BlockPos, plan: &Layout, mine: bool) {
        for d in &plan.bulk {
            let p = origin.offset(*d);
            match mine {
                true => self.mine.insert([p.x, p.y, p.z]),
                false => self.mine.remove(&[p.x, p.y, p.z]),
            };
        }
    }

    /// 站到北面摆整机，让它正面朝北，占的格子才和版面对得上。
    fn place_facing_north(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        self.go_north(at)?;
        self.place_at(item, at)?;
        // 放不下的整机，服务端回话后会撤掉。
        self.wait(1.0);
        let name = self.name(at);
        let id = self.id(item)?;
        let block = self.bindings().block_of(id);
        match self.game.block(at) == block {
            true => Ok(()),
            false => Err(format!("{item} 没按朝北摆下，现在是 {name}")),
        }
    }

    /// 在水坑上摆取水机。不走动就点得上最好；点不上就在旁边临时垫一块来点，摆完挖掉。
    fn place_on_water(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        if self.place_at(item, at).is_ok() {
            return Ok(());
        }
        let beside = crate::power::FLAT.map(|d| at.offset(d));
        let free = |p: &BlockPos| {
            let floor = self.is_solid(p.offset([0, -1, 0]));
            floor && !self.is_solid(*p) && !self.wet(*p)
        };
        let prop = beside.into_iter().find(free).ok_or("取水机旁边没处垫")?;
        let filler = self.filler()?;
        self.place_firmly(filler, prop)?;
        let done = self.place_at(item, at);
        self.break_cell(prop)?;
        done
    }

    /// 机器后面的件从南面摆：站在里侧摆，容易把自己圈在机器和传动中间。
    fn place_from_south(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        let goal = crate::path::mid(at.offset([0, 0, 2]));
        let south = self.go(goal, &move |_, p| {
            (p.x - at.x).abs() <= 1 && (at.z + 1..=at.z + 2).contains(&p.z)
        });
        match south.and_then(|()| self.place_at(item, at)) {
            Ok(()) => Ok(()),
            Err(_) => self.place_firmly(item, at),
        }
    }

    pub(super) fn go_north(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let goal = crate::path::mid(at.offset([0, 0, -3]));
        self.go(goal, &move |_, p| {
            p.x == at.x && (at.z - 3..=at.z - 2).contains(&p.z)
        })
    }

    /// 身边一块地面齐整、没有水也没有自己东西的地方。
    fn flat_spot(&mut self, plan: &Layout) -> Result<BlockPos, Stuck> {
        let me = self.cell();
        let near = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| (x, z)));
        let mut near: Vec<_> = near.collect();
        near.sort_unstable_by_key(|(x, z)| (x * x + z * z, *x, *z));
        let fits = |origin: BlockPos| {
            plan.cells().all(|d| {
                let p = origin.offset(d);
                let ours = self.mine.contains(&[p.x, p.y, p.z]);
                let floor = d[1] > 0 || self.is_solid(p.offset([0, -1, 0]));
                floor && !self.wet(p) && !ours && p != me
            })
        };
        let mut spots = near.into_iter().map(|(x, z)| me.offset([x, 0, z]));
        spots
            .find(|&o| fits(o))
            .ok_or_else(|| "附近没有平地搭流体线".to_owned())
    }

    /// 从后往前拆，收回背包。
    pub(super) fn tear_down(&mut self, origin: BlockPos, pieces: &[Piece]) -> Result<(), Stuck> {
        for (item, d) in pieces.iter().rev() {
            let at = origin.offset(*d);
            // 整机从北面拆：正面朝着这边，别的格挡不着。
            let done = match self.footprint(item).len() > 1 {
                true => self.go_north(at).and_then(|()| self.uproot(at, item)),
                false => self.uproot(at, item),
            };
            done.map_err(|e| format!("拆 {item}：{e}"))?;
        }
        // 坑里的水舀回桶里，下一条线接着用。
        for (_, d) in pieces.iter().filter(|p| p.0 == SHORE_PUMP) {
            let done = self.scoop(origin.offset(*d).offset([0, -1, 0]));
            done.map_err(|e| format!("舀回坑里的水：{e}"))?;
        }
        Ok(())
    }
}

impl Layout {
    /// 取水机脚下是水，得靠旁边已经摆好的东西点上去，所以放到最后。
    fn pumps_last(&mut self) {
        self.pieces.sort_by_key(|p| p.0 == SHORE_PUMP);
    }

    /// 版面要占的全部格子。
    fn cells(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        let pieces = self.pieces.iter().map(|p| p.1);
        pieces.chain(self.bulk.iter().copied())
    }
}
