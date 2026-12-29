//! 铁路在工厂运行态里的接线：事件、变电所用电、车站的进出货格和储罐、存档与只读查询。
//!
//! 车站是一台没有配方的普通机器，所以管道、传送带和漏斗按机器的规则进出它的货格和储罐；
//! 铁路推进时从进货格取货装车，到站卸进出货格。

use mw_items::{ItemId, ItemRegistry};
use mw_machine::{Dropped, Factory};
use mw_mod_factory::RailSetting;
use mw_mod_rail::{
    wagon_for, Cargo, RailSite, Rules, StationIo, StationView, TrainMark, Wagon, LOCOS, MAX_LINE,
    MAX_NEED, MAX_SLOT, SUBSTATION_POWER, WAGONS,
};
use mw_world::{BlockPos, BlockRegistry, Coord, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::{FactoryState, Industry};

/// 铁路供电端与无供电车站方块名，不带 `base:`。
pub(crate) const SUBSTATION: &str = "rail_substation";
pub(crate) const STATION: &str = "rail_station";

/// 用电登记的序号从这里起，与别的登记表错开。
const SEQ_BASE: u32 = 1 << 25;

/// 一个世界里的铁路连同变电所的用电登记。
pub(crate) struct Rail {
    site: RailSite,
    loads: CameraLoads,
}

/// 车站的进出货口。
struct Slots<'a>(&'a mut Industry);

impl StationIo for Slots<'_> {
    fn stock(&mut self, station: BlockPos3) -> Vec<(Cargo, u64)> {
        let held = self.0.with_machine(at(station), |m| {
            let items = m.input.items().into_iter();
            let mut out: Vec<(Cargo, u64)> =
                items.map(|(i, n)| (Cargo::Item(i), u64::from(n))).collect();
            for tank in &m.tanks_in {
                let tank = tank.read().unwrap_or_else(|e| e.into_inner());
                if let Some((fluid, n)) = tank.contents() {
                    out.push((Cargo::Fluid(fluid), u64::from(n)));
                }
            }
            out
        });
        // 两个进液罐装着同一种时合成一条。
        let mut merged = std::collections::BTreeMap::new();
        for (cargo, n) in held.unwrap_or_default() {
            *merged.entry(cargo).or_insert(0) += n;
        }
        merged.into_iter().collect()
    }

    fn take(&mut self, station: BlockPos3, cargo: Cargo, n: u64) -> u64 {
        let mut left = u32::try_from(n).unwrap_or(u32::MAX);
        let got = self.0.with_machine(at(station), |m| match cargo {
            Cargo::Item(item) => u64::from(m.input.extract(item, left)),
            Cargo::Fluid(fluid) => {
                let mut got = 0;
                for tank in &m.tanks_in {
                    let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
                    if tank.contents().is_some_and(|c| c.0 == fluid) {
                        let n = tank.drain(left).map_or(0, |c| c.1);
                        left -= n;
                        got += u64::from(n);
                    }
                }
                got
            }
        });
        got.unwrap_or(0)
    }

    fn arrived(&mut self, station: BlockPos3, cargo: Cargo) -> u64 {
        let held = self.0.with_machine(at(station), |m| match cargo {
            Cargo::Item(item) => {
                let items = m.output.items().into_iter();
                items.filter(|s| s.0 == item).map(|s| u64::from(s.1)).sum()
            }
            Cargo::Fluid(fluid) => m
                .tanks_out
                .iter()
                .filter_map(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
                .filter(|c| c.0 == fluid)
                .map(|c| u64::from(c.1))
                .sum(),
        });
        held.unwrap_or(0)
    }

    fn put(&mut self, station: BlockPos3, cargo: Cargo, n: u64) -> u64 {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let put = self.0.with_machine(at(station), |m| match cargo {
            Cargo::Item(item) => m.output.insert(item, n),
            Cargo::Fluid(fluid) => m.tanks_out.first().map_or(0, |tank| {
                let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
                tank.fill(fluid, n).unwrap_or(0)
            }),
        });
        u64::from(put.unwrap_or(0))
    }

    fn class(&self, item: u32) -> Wagon {
        let items = self.0.items();
        let def = items.get(ItemId(item));
        wagon_for(&def.key, def.food.is_some())
    }
}

type BlockPos3 = [Coord; 3];

/// 流体多少毫升算一件。
const FLUID_PIECE: u64 = 100;

fn clamp(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn at(p: BlockPos3) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

/// 物品和流体编号；没登记的记 0，对应的车和燃料认不出。
fn rules(items: &ItemRegistry, fluid: impl Fn(&str) -> Option<u32>) -> Rules {
    let item = |k: &str| items.id(k).map_or(0, |i| i.0);
    Rules {
        locos: LOCOS.map(item),
        wagons: WAGONS.map(item),
        coal: item("coal"),
        ash: item("ash"),
        water: fluid("water").unwrap_or(0),
        diesel: fluid("diesel").unwrap_or(0),
    }
}

impl Rail {
    pub(crate) fn new(blocks: &dyn BlockRegistry, industry: &Industry) -> Self {
        let rules = rules(industry.items(), |k| industry.shop.fluid_id(k));
        Self {
            site: RailSite::new(blocks, rules),
            loads: CameraLoads::skipping(SEQ_BASE),
        }
    }

    /// 喂世界事件，返回拆掉的车站名下的货和车辆。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self.site.apply(world, events).into_iter();
        gone.map(|(pos, stock)| {
            let mut out = Dropped {
                pos,
                items: Vec::new(),
                fluids: Vec::new(),
            };
            for (cargo, n) in stock {
                let n = u32::try_from(n).unwrap_or(u32::MAX);
                match cargo {
                    Cargo::Item(i) => out.items.push((i, n)),
                    Cargo::Fluid(f) => out.fluids.push((f, n)),
                }
            }
            out
        })
        .collect()
    }

    /// 推进前把变电所的用电申请对齐。
    pub(crate) fn sync_loads(&mut self, factory: &mut Factory) {
        let demands = self.site.substations().map(|p| (p, SUBSTATION_POWER));
        self.loads.sync(factory, demands.collect());
    }

    /// 电网结算之后调用：先收下供电结果，再推进列车。
    pub(crate) fn advance(&mut self, industry: &mut Industry, ms: u64) {
        for (substation, on) in self.loads.results() {
            self.site.set_powered(substation, on);
        }
        self.site.advance(ms, &mut Slots(industry));
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.site.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.site.load(bytes)
    }
}

impl FactoryState {
    /// 取走铁路上次以来的交货，换成任务计数：`rail:hauled`（件，流体每 100 毫升算一件）、
    /// 按货分开的 `rail:hauled/<键>` 和按机车分开的 `rail:trip/<机车>`。
    pub fn take_rail_signals(&mut self) -> Vec<(String, u32)> {
        let got = self.rail.site.take_delivered();
        let mut out = Vec::new();
        let mut total = 0u64;
        for (cargo, n) in got.cargo {
            let (key, n) = match cargo {
                Cargo::Item(item) => (self.item_key(item), n),
                Cargo::Fluid(fluid) => {
                    let key = self.industry.fluid_key(fluid).map(str::to_owned);
                    (key, n.div_ceil(FLUID_PIECE))
                }
            };
            total += n;
            if let Some(key) = key {
                out.push((format!("rail:hauled/{key}"), clamp(n)));
            }
        }
        if total > 0 {
            out.push(("rail:hauled".to_owned(), clamp(total)));
        }
        for (event, n) in got.events {
            out.push((format!("rail:{}", event.name()), n));
        }
        for (name, n) in ["steam", "diesel", "electric"].into_iter().zip(got.trips) {
            if n > 0 {
                out.push((format!("rail:trip/{name}"), n));
            }
        }
        out
    }

    /// `pos` 处货运车站的状态；不是车站为 `None`。
    pub fn rail_view(&self, pos: BlockPos) -> Option<StationView> {
        self.rail.site.view(pos)
    }

    /// `setting` 现在能不能用在 `pos` 上：是车站，数没超上限。
    pub(crate) fn rail_fits(&self, pos: BlockPos, setting: RailSetting) -> bool {
        let in_range = match setting {
            RailSetting::Line(n) => n <= MAX_LINE,
            RailSetting::Slot(n) => n <= MAX_SLOT,
            RailSetting::WaitFull(_) | RailSetting::Priority(_) => true,
            RailSetting::Takes(n) => n <= WAGONS.len() as u16,
            RailSetting::Need(n) => n <= MAX_NEED,
        };
        in_range && self.rail_view(pos).is_some()
    }

    /// 改车站的一项设置；不是车站、数太大，或换线路号时车还在外面返回 `false`。
    pub fn set_rail(&mut self, pos: BlockPos, setting: RailSetting) -> bool {
        let site = &mut self.rail.site;
        match setting {
            RailSetting::Line(n) => site.set_line(pos, n),
            RailSetting::Slot(n) => site.set_slot(pos, n),
            RailSetting::WaitFull(on) => site.set_wait_full(pos, on),
            RailSetting::Priority(on) => site.set_priority(pos, on),
            RailSetting::Takes(n) => site.set_takes(pos, n as u8),
            RailSetting::Need(n) => site.set_need(pos, n),
        }
    }

    /// `center` 水平 `radius` 格以内的列车，画面用。
    pub fn train_marks(&self, center: [Coord; 3], radius: i32) -> Vec<TrainMark> {
        self.rail.site.marks(center, radius)
    }
}
