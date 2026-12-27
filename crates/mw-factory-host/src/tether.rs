//! 缆绳锚点在工厂运行态里的接线：事件、用电、进货格、存档和查询。
//!
//! 锚点是一台没有配方的普通机器，所以管道、分拣和漏斗按机器的规则往它的进货格里送缆段。

use mw_items::ItemRegistry;
use mw_machine::{Dropped, Factory};
use mw_mod_tether::{AnchorIo, AnchorView, TetherSite};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::{FactoryState, Industry};

/// 锚点方块和缆段物品，不带 `base:`。
const ANCHOR: &str = "tether_anchor_t6";
const SEGMENT: &str = "tether_segment";
/// 用电登记的序号从这里起，与探头、站点、港口、仓库、发射场错开。
const SEQ_BASE: u32 = 1 << 24;

/// 一个世界里的缆绳锚点连同它们的用电登记。
pub(crate) struct Tether {
    site: TetherSite,
    loads: CameraLoads,
    segment: Option<u32>,
}

struct Slots<'a> {
    industry: &'a mut Industry,
    segment: Option<u32>,
}

impl AnchorIo for Slots<'_> {
    fn take_segment(&mut self, anchor: BlockPos) -> bool {
        let Some(item) = self.segment else {
            return false;
        };
        let got = self
            .industry
            .with_machine(anchor, |m| m.input.extract(item, 1));
        got.unwrap_or(0) == 1
    }
}

impl Tether {
    pub(crate) fn new(blocks: &dyn BlockRegistry, items: &ItemRegistry) -> Self {
        Self {
            site: TetherSite::new(blocks, ANCHOR),
            loads: CameraLoads::skipping(SEQ_BASE),
            segment: items.id(SEGMENT).map(|i| i.0),
        }
    }

    /// 喂世界事件；拆掉的锚点把放下的缆段掉出来。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self.site.apply(world, events).into_iter();
        let segment = self.segment;
        gone.filter_map(|(pos, n)| {
            let items = vec![(segment?, n)];
            (n > 0).then(|| Dropped {
                pos,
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
    pub(crate) fn advance(&mut self, industry: &mut Industry, ms: u64) {
        for (anchor, on) in self.loads.results() {
            self.site.set_power(anchor, on);
        }
        let segment = self.segment;
        self.site.advance(ms, &mut Slots { industry, segment });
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
