//! 缆绳锚点在工厂运行态里的接线：事件、用电、进货格、存档和查询。
//!
//! 锚点是一台没有配方的普通机器，所以管道、分拣和漏斗按机器的规则往它的进货格里送缆段。

use mw_items::ItemRegistry;
use mw_machine::{Dropped, Factory};
use mw_mod_launch::Cargo;
use mw_mod_tether::{AnchorIo, AnchorView, Down, Pod, TetherSite};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::launch::Launch;
use crate::{FactoryState, Industry};

/// 锚点方块和缆段、爬升器、货舱物品，不带 `base:`。
pub(crate) const ANCHOR: &str = "tether_anchor_t6";
const SEGMENT: &str = "tether_segment";
const CLIMBER: &str = "tether_climber";
const STATION: &str = "tether_station";
const CORE: &str = "tether_core";
const PODS: [(&str, Pod); 8] = [
    ("tether_pod_power", Pod::Power),
    ("tether_pod_water", Pod::Water),
    ("tether_pod_crystal", Pod::Crystal),
    ("tether_pod_fiber", Pod::Fiber),
    ("tether_pod_alloy", Pod::Alloy),
    ("tether_pod_dock", Pod::Dock),
    ("tether_pod_assembly", Pod::Assembly),
    ("tether_pod_probe", Pod::Probe),
];
/// 各种舱带下来的东西和件数；前三种和同类微重力火箭带回的一样多。
const GOODS: [(Pod, &str, u32); 5] = [
    (Pod::Crystal, "orb_crystal", 4),
    (Pod::Fiber, "orb_fiber", 8),
    (Pod::Alloy, "orb_alloy", 2),
    (Pod::Assembly, "orb_girder", 1),
    (Pod::Probe, "stellar_particle", 8),
];
/// 用电登记的序号从这里起，与探头、站点、港口、仓库、发射场错开。
const SEQ_BASE: u32 = 1 << 25;

/// 一个世界里的缆绳锚点连同它们的用电登记。
pub(crate) struct Tether {
    site: TetherSite,
    loads: CameraLoads,
    items: Items,
}

#[derive(Clone, Copy)]
struct Items {
    segment: Option<u32>,
    climber: Option<u32>,
    station: Option<u32>,
    core: Option<u32>,
    pods: [Option<u32>; 8],
    goods: [Option<u32>; 5],
}

impl Items {
    fn pod(&self, pod: Pod) -> Option<u32> {
        let at = PODS.iter().position(|(_, p)| *p == pod)?;
        self.pods[at]
    }

    fn goods(&self, pod: Pod) -> Option<(u32, u32)> {
        let at = GOODS.iter().position(|(p, ..)| *p == pod)?;
        Some((self.goods[at]?, GOODS[at].2))
    }
}

struct Slots<'a> {
    industry: &'a mut Industry,
    launch: &'a mut Launch,
    items: Items,
}

impl Slots<'_> {
    fn take_one(&mut self, anchor: BlockPos, item: Option<u32>) -> bool {
        let Some(item) = item else {
            return false;
        };
        let got = self
            .industry
            .with_machine(anchor, |m| m.input.extract(item, 1));
        got.unwrap_or(0) == 1
    }

    fn holds(&mut self, anchor: BlockPos, item: Option<u32>) -> bool {
        let Some(item) = item else {
            return false;
        };
        let count = self.industry.read_machine(anchor, |m| m.input.count(item));
        count.unwrap_or(0) > 0
    }
}

impl AnchorIo for Slots<'_> {
    fn take_segment(&mut self, anchor: BlockPos) -> bool {
        self.take_one(anchor, self.items.segment)
    }

    fn take_climber(&mut self, anchor: BlockPos) -> bool {
        self.take_one(anchor, self.items.climber)
    }

    fn has_climber(&mut self, anchor: BlockPos) -> bool {
        self.holds(anchor, self.items.climber)
    }

    fn take_station(&mut self, anchor: BlockPos) -> bool {
        self.take_one(anchor, self.items.station)
    }

    fn has_station(&mut self, anchor: BlockPos) -> bool {
        self.holds(anchor, self.items.station)
    }

    fn take_core(&mut self, anchor: BlockPos) -> bool {
        self.take_one(anchor, self.items.core)
    }

    fn has_core(&mut self, anchor: BlockPos) -> bool {
        self.holds(anchor, self.items.core)
    }

    fn take_pod(&mut self, anchor: BlockPos, wanted: &dyn Fn(Pod) -> bool) -> Option<Pod> {
        let pods = self.items.pods;
        let mut found = PODS.iter().zip(pods);
        found
            .find(|((_, pod), item)| wanted(*pod) && self.take_one(anchor, *item))
            .map(|(&(_, pod), _)| pod)
    }

    fn deliver(&mut self, pod: Pod) -> bool {
        // 电池和水随时都收；加工要站已对接、有电有氧。
        let cargo = match pod {
            Pod::Power => Cargo::Batteries,
            // 舱段不经过这里。
            Pod::Dock => return true,
            Pod::Water => Cargo::Water,
            Pod::Crystal | Pod::Fiber | Pod::Alloy | Pod::Assembly | Pod::Probe => Cargo::Process,
        };
        self.launch.supply(cargo)
    }

    fn unload(&mut self, anchor: BlockPos, pod: Pod, back: Down) -> bool {
        let found = match back {
            Down::Goods => self.items.goods(pod),
            Down::Pod => self.items.pod(pod).map(|id| (id, 1)),
        };
        // 物品表里没有的东西卸掉，别把车扣住。
        let Some((item, n)) = found else {
            return true;
        };
        let put = self.industry.with_machine(anchor, |m| {
            let fits = m.output.space(item) >= n;
            if fits {
                m.output.insert(item, n);
            }
            fits
        });
        put.unwrap_or(false)
    }
}

impl Tether {
    pub(crate) fn new(blocks: &dyn BlockRegistry, items: &ItemRegistry) -> Self {
        Self {
            site: TetherSite::new(blocks, ANCHOR),
            loads: CameraLoads::skipping(SEQ_BASE),
            items: {
                let id = |key: &str| items.id(key).map(|i| i.0);
                Items {
                    segment: id(SEGMENT),
                    climber: id(CLIMBER),
                    station: id(STATION),
                    core: id(CORE),
                    pods: PODS.map(|(key, _)| id(key)),
                    goods: GOODS.map(|(_, key, _)| id(key)),
                }
            },
        }
    }

    /// 喂世界事件；拆掉的锚点把缆段、爬升器和没送到的货舱掉出来。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self.site.apply(world, events).into_iter();
        let ids = self.items;
        gone.filter_map(|g| {
            let mut items = Vec::new();
            let mut add = |id: Option<u32>, n: u32| {
                items.extend(id.filter(|_| n > 0).map(|id| (id, n)));
            };
            add(ids.segment, g.segments);
            add(ids.climber, u32::from(g.climbers));
            add(ids.station, u32::from(g.stations));
            add(ids.core, u32::from(g.core));
            let sections = PODS.iter().position(|(_, p)| *p == Pod::Dock);
            add(sections.and_then(|at| ids.pods[at]), u32::from(g.dock));
            for (&(_, pod), id) in PODS.iter().zip(ids.pods) {
                let lost = g.pods.iter().filter(|p| **p == Some(pod)).count();
                add(id, lost as u32);
            }
            for pod in g.goods.into_iter().flatten() {
                if let Some((id, n)) = ids.goods(pod) {
                    add(Some(id), n);
                }
            }
            (!items.is_empty()).then(|| Dropped {
                pos: g.pos,
                items,
                fluids: Vec::new(),
            })
        })
        .collect()
    }

    /// 推进前把用电申请对齐。
    pub(crate) fn sync_loads(&mut self, factory: &mut Factory) {
        self.loads.sync(factory, self.site.demands());
    }

    /// 电网结算之后调用。
    pub(crate) fn advance(&mut self, industry: &mut Industry, launch: &mut Launch, ms: u64) {
        for (anchor, on) in self.loads.results() {
            self.site.set_power(anchor, on);
        }
        let items = self.items;
        self.site.advance(
            ms,
            &mut Slots {
                industry,
                launch,
                items,
            },
        );
    }

    pub(crate) fn views(&self) -> impl Iterator<Item = (BlockPos, AnchorView)> + '_ {
        self.site.views()
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.site.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.site.load(bytes)
    }
}

impl FactoryState {
    /// `pos` 处缆绳锚点的状态；不是锚点为 `None`。
    pub fn tether_view(&self, pos: BlockPos) -> Option<AnchorView> {
        self.tether.site.view(pos)
    }
}
