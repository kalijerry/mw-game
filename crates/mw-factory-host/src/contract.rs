//! 工程合同在工厂运行态里的接线：事件、用电、合同台和工地台的进出货格、按钮、存档与待建方块。
//!
//! 两种台子都是没有配方的普通机器，所以管道、分拣和漏斗按机器的规则进出它们的货格。

use mw_machine::{Dropped, Factory};
use mw_mod_contract::{ContractSite, Depot, OfficeView, SiteView, Stock};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::{FactoryState, Industry};

/// 合同台、检测台和工地台的方块名，不带 `base:`。
pub(crate) const BLOCKS: [&str; 3] = ["contract_desk", "contract_bench", "contract_site"];
/// 用电登记的序号从这里起，与探头、站点、港口、仓库和统筹错开。
const SEQ_BASE: u32 = 1 << 23;

/// 一个世界里的工程合同连同它们的用电登记。
pub(crate) struct Contracts {
    site: ContractSite,
    loads: CameraLoads,
}

struct Slots<'a>(&'a mut Industry);

fn at(p: [i64; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl Depot for Slots<'_> {
    fn peek(&mut self, desk: [i64; 3]) -> Stock {
        let held = self.0.with_machine(at(desk), |m| m.input.items());
        let items = self.0.items();
        let mut out = Stock::new();
        for (id, n) in held.unwrap_or_default() {
            let key = items.get(mw_items::ItemId(id)).key.clone();
            *out.entry(key).or_default() += u64::from(n);
        }
        out
    }

    fn take(&mut self, desk: [i64; 3], item: &str, n: u64) -> u64 {
        let Some(id) = self.0.items().id(item) else {
            return 0;
        };
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let got = self.0.with_machine(at(desk), |m| m.input.extract(id.0, n));
        u64::from(got.unwrap_or(0))
    }

    fn give(&mut self, desk: [i64; 3], item: &str, n: u64) -> u64 {
        let Some(id) = self.0.items().id(item) else {
            return 0;
        };
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let put = self.0.with_machine(at(desk), |m| m.output.insert(id.0, n));
        u64::from(put.unwrap_or(0))
    }
}

impl Contracts {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Result<Self, String> {
        let book = mw_mod_contract::builtin_book().map_err(|e| e.to_string())?;
        Ok(Self {
            site: ContractSite::new(book, blocks, BLOCKS),
            // 传动带动时检测台靠人手，只收合同台那一份电。
            loads: CameraLoads::skipping(SEQ_BASE).on_drives(mw_mod_contract::DESK_POWER),
        })
    }

    /// 喂世界事件，返回拆掉的台子手上的货。
    pub(crate) fn apply(
        &mut self,
        industry: &Industry,
        world: &World,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        let gone = self.site.apply(world, events).into_iter();
        gone.map(|(pos, stock)| Dropped {
            pos,
            items: stock
                .into_iter()
                .filter_map(|(key, n)| {
                    let id = industry.items().id(&key)?;
                    Some((id.0, u32::try_from(n).unwrap_or(u32::MAX)))
                })
                .collect(),
            fluids: Vec::new(),
        })
        .collect()
    }

    /// 推进前把用电申请对齐。
    pub(crate) fn sync_loads(&mut self, factory: &mut Factory) {
        self.loads.sync(factory, self.site.demands());
    }

    /// 电网结算之后调用：先收下供电结果，再收货、检测和发货。
    pub(crate) fn advance(&mut self, industry: &mut Industry, ms: u64) {
        for (desk, on) in self.loads.results() {
            self.site.set_power(desk, on);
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
    /// `pos` 处合同台的状态；不是合同台为 `None`。
    pub fn contract_view(&self, pos: BlockPos) -> Option<OfficeView> {
        self.contracts.site.office_view(pos)
    }

    /// `pos` 处工地台的状态；不是工地台为 `None`。
    pub fn contract_site_view(&self, pos: BlockPos) -> Option<SiteView> {
        self.contracts.site.site_view(pos)
    }

    /// 在 `pos` 处的台子能乘建成的干线到哪。
    pub fn contract_ride(&self, pos: BlockPos) -> Option<BlockPos> {
        self.contracts.site.ride(pos).map(|r| r.1)
    }

    /// 按下合同台页面上的按钮；不是这类按钮或按不了时返回假。
    pub(crate) fn press_contract(&mut self, p: BlockPos, key: &str) -> bool {
        self.contracts.site.press(p, key)
    }

    /// 那里有没有这个按钮。
    pub(crate) fn contract_pressable(&self, p: BlockPos, key: &str) -> bool {
        self.contracts.site.pressable(p, key)
    }

    /// 验收后还没长出来的方块：位置和方块名。
    pub fn contract_builds(&self) -> impl Iterator<Item = (BlockPos, &str)> + '_ {
        self.contracts.site.builds()
    }

    /// 宿主处理过了这些格子。
    pub fn contract_built(&mut self, cells: &[BlockPos]) {
        self.contracts.site.built(cells);
    }

    /// 取走合同的进展，供任务书计数。
    pub fn take_contract_milestones(&mut self) -> Vec<String> {
        self.contracts.site.take_milestones()
    }
}
