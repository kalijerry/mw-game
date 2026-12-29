//! 立体仓库在工厂运行态里的接线：事件、用电、操作台的进出货格、存档、查询和堆垛机画面。
//!
//! 操作台是一台没有配方的普通机器，所以管道、分拣和漏斗按机器的规则进出它的货格。

use mw_machine::{Dropped, Factory};
use mw_mod_factory::{parse_bay, parse_haul, parse_lane, parse_launch, parse_rail};
use mw_mod_highbay::{CraneView, DeskIo, HighBaySite, WarehouseView};
use mw_world::{body::turned, delta3, BlockPos, BlockRegistry, Coord, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::{item_color, CartMark, FactoryState, Industry};

/// 操作台、堆垛机和货架方块，不带 `base:`。
pub(crate) const DESK: &str = "warehouse_desk_t4";
const CRANE: &str = "stacker_crane_t4";
const RACK: &str = "high_rack_t4";
/// 用电登记的序号从这里起，与探头、站点、港口错开。
const SEQ_BASE: u32 = 1 << 22;

/// 一个世界里的立体仓库连同它们的用电登记。
pub(crate) struct HighBay {
    site: HighBaySite,
    loads: CameraLoads,
}

struct DeskSlots<'a>(&'a mut Industry);

impl DeskIo for DeskSlots<'_> {
    fn pull(&mut self, desk: BlockPos, room: u64) -> Vec<(u32, u64)> {
        let mut left = u32::try_from(room).unwrap_or(u32::MAX);
        let taken = self.0.with_machine(desk, |m| {
            let mut out = Vec::new();
            for (item, have) in m.input.items() {
                let n = m.input.extract(item, have.min(left));
                left -= n;
                if n > 0 {
                    out.push((item, u64::from(n)));
                }
            }
            out
        });
        taken.unwrap_or_default()
    }

    fn push(&mut self, desk: BlockPos, item: u32, n: u64) -> u64 {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let put = self.0.with_machine(desk, |m| m.output.insert(item, n));
        u64::from(put.unwrap_or(0))
    }
}

impl HighBay {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            site: HighBaySite::new(blocks, DESK, CRANE, RACK),
            loads: CameraLoads::skipping(SEQ_BASE),
        }
    }

    /// 喂世界事件，返回拆掉的操作台和货架里的货。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self.site.apply(world, events).into_iter();
        gone.map(|(pos, stock)| Dropped {
            pos,
            items: stock
                .into_iter()
                .map(|(item, n)| (item, u32::try_from(n).unwrap_or(u32::MAX)))
                .collect(),
            fluids: Vec::new(),
        })
        .collect()
    }

    /// 推进前把用电申请对齐。
    pub(crate) fn sync_loads(&mut self, factory: &mut Factory) {
        self.loads.sync(factory, self.site.demands());
    }

    /// 电网结算之后调用：先收下供电结果，再推进存取。
    pub(crate) fn advance(&mut self, industry: &mut Industry, ms: u64) {
        for (desk, on) in self.loads.results() {
            self.site.set_power(desk, on);
        }
        self.site.advance(ms, &mut DeskSlots(industry));
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.site.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.site.load(bytes)
    }
}

impl FactoryState {
    /// `pos` 处仓库操作台的状态；不是操作台为 `None`。
    pub fn bay_view(&self, pos: BlockPos) -> Option<WarehouseView> {
        self.highbay.site.view(pos)
    }

    /// 设 `desk` 这座仓库发哪种货，`None` 是停发；不是操作台返回 `false`。
    pub fn set_bay_order(&mut self, desk: BlockPos, item: Option<u32>) -> bool {
        self.highbay.site.set_order(desk, item)
    }

    /// 按发货按钮的设置文本（`bay:<物品键>`）设单；不是操作台或没有这种货返回 `false`。
    pub fn order_bay(&mut self, desk: BlockPos, spec: &str) -> bool {
        parse_bay(spec).is_some() && self.apply_order(desk, spec) == Some(Ok(()))
    }

    /// 航线号、发货单和发射令现在能不能用在 `pos` 上；不是这几种设置为 `None`。
    pub(crate) fn order_fits(&self, pos: BlockPos, spec: &str) -> Option<bool> {
        if parse_haul(spec).is_some() {
            return Some(self.haul_view(pos).is_some());
        }
        if let Some(setting) = parse_rail(spec) {
            return Some(self.rail_fits(pos, setting));
        }
        if let Some(route) = parse_lane(spec) {
            return Some(route <= mw_mod_seaport::MAX_ROUTE && self.dock_view(pos).is_some());
        }
        if parse_launch(spec).is_some() {
            return Some(self.launch_view(pos).is_some());
        }
        parse_bay(spec).map(|item| self.bay_accepts(pos, item))
    }

    /// `desk` 能不能按这张发货单设：是操作台，货也认得。
    fn bay_accepts(&self, desk: BlockPos, item: Option<&str>) -> bool {
        let known = item.is_none_or(|k| self.industry.items().id(k).is_some());
        known && self.bay_view(desk).is_some()
    }

    /// 联机的航线号、发射令和发货单；不是这几种设置为 `None`。
    pub(crate) fn apply_order(&mut self, pos: BlockPos, spec: &str) -> Option<Result<(), String>> {
        if let Some(setting) = parse_haul(spec) {
            let set = self.set_haul(pos, setting);
            let why = format!("{pos:?} 处改不了发运：不是发运场、数不对，或件还在路上");
            return Some(set.then_some(()).ok_or(why));
        }
        let rail = parse_rail(spec).map(|setting| self.set_rail(pos, setting));
        if let Some(set) = rail {
            let why = format!("{pos:?} 处改不了线路：不是货运车站、号太大，或车还在外面");
            return Some(set.then_some(()).ok_or(why));
        }
        if let Some(route) = parse_lane(spec) {
            let set = self.set_dock_route(pos, route);
            return Some(
                set.then_some(())
                    .ok_or(format!("{pos:?} 处不是港口调度台，或航线号太大")),
            );
        }
        if parse_launch(spec).is_some() {
            let set = self.order_launch(pos, spec);
            return Some(
                set.then_some(())
                    .ok_or(format!("{pos:?} 处不是发射场，或台上没有加满的火箭")),
            );
        }
        let item = parse_bay(spec)?;
        let id = item.map(|k| self.industry.items().id(k).map(|i| i.0));
        let set = id != Some(None) && self.set_bay_order(pos, id.flatten());
        Some(
            set.then_some(())
                .ok_or(format!("{pos:?} 处不是仓库操作台，或没有这种货")),
        )
    }

    /// `center` 各轴 `radius` 格以内的堆垛机载货台，当搬运车画。
    pub(crate) fn crane_marks(&self, center: [Coord; 3], radius: i32) -> Vec<CartMark> {
        let near = |p| {
            delta3(p, center)
                .iter()
                .all(|d| d.unsigned_abs() <= radius.unsigned_abs())
        };
        let cranes = self.highbay.site.cranes();
        cranes
            .map(|c| self.carriage(c))
            .filter(|m| near(m.position().map(|v| v.floor() as Coord)))
            .collect()
    }

    /// 去程从堆垛机走到货位，回程反过来；两头都在巷道里，先升降后行走。
    fn carriage(&self, crane: CraneView) -> CartMark {
        let home = [crane.home.x, crane.home.y, crane.home.z];
        let spot = crane.at.spot;
        let [x, _, z] = turned([0, 0, spot.along as i32], crane.turn);
        let there = crane.home.offset([x, spot.up as i32, z]);
        let there = [there.x, there.y, there.z];
        let (from, to) = if crane.at.back {
            (there, home)
        } else {
            (home, there)
        };
        let total = crane.at.total_ms;
        let gone = total.saturating_sub(crane.at.left_ms);
        let permille = (gone * 1000).checked_div(total).unwrap_or(0);
        let rate = 1_000_000_u64.checked_div(total).filter(|_| crane.at.moving);
        let load = crane.at.load;
        let key = load.and_then(|(item, _)| self.item_key(item));
        CartMark {
            from,
            to,
            cruise: there[1],
            permille: permille as u32,
            rate: rate.unwrap_or(0) as u32,
            count: load.map_or(0, |(_, n)| n as u32),
            color: key.map_or(0x009a_a4ac, |k| item_color(&k)),
            route: Vec::new(),
        }
    }
}
