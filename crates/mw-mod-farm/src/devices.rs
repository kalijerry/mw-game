//! 被动农区机器：养鱼塘、大型养鱼塘、鱼篓、汁嘴、苗圃、集雨桶。每块方块一座独立站点。
//! 周期、产量和容量取自 `mw_crops::bio_cls_machine_later`；周围方块经站点的世界读取请求查看。
//!
//! 命令：`feed 份`（养鱼塘，1/4 份饲料）、`water 份` 与 `load 树苗甲 树苗乙`（苗圃）、`take`（取走产物，回执是数量）。
//! 暂定：鱼塘正下方 3×3（大型 5×5）须全是水；鱼篓须挨着水；汁嘴须水平挨着枫原木；
//! 苗圃产物记作一棵混合树苗；集雨桶下雨时每 30 秒进 1/4 份水（不查头顶是否露天）；本宿主没有供电，耗能机器按常开运转。
use crate::device_kind::Kind;
use crate::device_stock::unload;
use mw_crops::bio_cls_machine_later::{
    pond_fish, rain_catcher_fill, sap_stored, trap_fish, FISH_TRAP_CAP, NURSERY_WATER_QUARTERS,
    POND_T1_FEED_QUARTERS, POND_T1_SIDE, POND_T3_FEED_QUARTERS, POND_T3_SIDE,
    RAIN_CATCHER_CAPACITY_QUARTERS, SAP_CAPACITY_QUARTERS,
};
use mw_genome::{Dec, Enc};
use mw_runtime::sites::world_link::{Outbox, RainAware, WorldRequest, WorldRequests};
use mw_runtime::sites::{parse, Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module};
use std::num::NonZeroU64;
mod site_farm_device;

/// 站点系统与存档域标识。
pub const FARM_DEVICES_ID: &str = "base:farm_devices";
/// 方块与放置参数。
pub const DEVICE_BLOCKS: [(&str, &str); 6] = [
    ("base:fish_pond_t1", "pond"),
    ("base:fish_pond_t3", "large_pond"),
    ("base:fish_trap", "trap"),
    ("base:sap_tap", "sap_tap"),
    ("base:nursery_t2", "nursery"),
    ("base:rain_catcher", "rain_catcher"),
];
/// 宿主读世界时需要认得出的方块。
pub const DEVICE_PROBES: [&str; 2] = [WATER, MAPLE];
/// 按坐标访问被动机器。
pub type FarmDeviceSnapshot = SiteViews<FarmDeviceView>;

pub(super) const WATER: &str = "base:water";
pub(super) const MAPLE: &str = "base:log_maple";
/// 每隔多久重新查看周围方块。
const PROBE_MS: u64 = 10_000;

/// 一台被动机器的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarmDeviceView {
    /// 放置参数名。
    pub kind: &'static str,
    /// 周围方块是否符合要求。
    pub placed_well: bool,
    /// 饲料或水，1/4 份。
    pub supply: u32,
    /// 待取产物：鱼数、树液 1/4 份数或树苗数。
    pub pending: u32,
    /// 本周期已走的游戏毫秒。
    pub progress_ms: u64,
    requests: Vec<WorldRequest>,
    rain_seen: Option<bool>,
}

impl WorldRequests for FarmDeviceView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl RainAware for FarmDeviceView {
    fn rain_seen(&self) -> Option<bool> {
        self.rain_seen
    }
}

/// 一台被动机器站点。
#[derive(Clone)]
pub struct FarmDevice {
    kind: Kind,
    placed_well: bool,
    supply: u32,
    pending: u32,
    progress: u64,
    probe: u64,
    raining: bool,
    saplings: Option<(String, String)>,
    out: Outbox,
}

impl FarmDevice {
    fn look(&mut self) {
        let offsets = self.kind.offsets();
        if !offsets.is_empty() && self.out.pending().is_empty() {
            // 请求箱最多挂一条，一定排得进。
            let _ = self.out.read(offsets);
        }
    }
    fn runnable(&self) -> bool {
        self.placed_well
            && match self.kind {
                Kind::Pond => self.supply >= POND_T1_FEED_QUARTERS,
                Kind::LargePond => self.supply >= POND_T3_FEED_QUARTERS,
                Kind::Trap => self.pending < FISH_TRAP_CAP,
                Kind::SapTap => self.pending < SAP_CAPACITY_QUARTERS,
                Kind::Nursery => self.saplings.is_some() && self.supply >= NURSERY_WATER_QUARTERS,
                Kind::RainCatcher => self.raining && self.pending < RAIN_CATCHER_CAPACITY_QUARTERS,
            }
    }
    fn complete(&mut self) {
        let period = self.kind.period_ms();
        match self.kind {
            Kind::Pond | Kind::LargePond => {
                let large = self.kind == Kind::LargePond;
                let side = if large { POND_T3_SIDE } else { POND_T1_SIDE };
                let (fish, rest) = pond_fish(large, side, self.supply, period);
                self.supply = rest;
                self.pending = self.pending.saturating_add(fish);
            }
            Kind::Trap => self.pending = trap_fish(self.pending, period),
            Kind::SapTap => self.pending = sap_stored(self.pending, period),
            Kind::RainCatcher => self.pending = rain_catcher_fill(self.pending, 1, self.raining),
            Kind::Nursery => {
                self.supply -= NURSERY_WATER_QUARTERS;
                self.saplings = None;
                self.pending = self.pending.saturating_add(1);
            }
        }
    }
    fn add_supply(&mut self, args: &[&str]) -> Result<(), String> {
        let [n] = args else {
            return Err("应给出份数".into());
        };
        let n: u32 = parse(n)?;
        self.supply = self.supply.checked_add(n).ok_or("份数过多")?;
        Ok(())
    }
}

/// 被动农区机器模块，供站点宿主装入。
pub struct FarmDevicesModule;
