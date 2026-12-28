//! 站点对外的读数：窗口与测试只看这里。
use super::{CultureMilestones, Part};
use mw_culture::{StallReason, VatStall};
use mw_genome::Genome;
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::world_link::{WorldRequest, WorldRequests};
use std::collections::BTreeMap;

/// 一次原子结算后的可见账目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CultureView {
    /// 活菌数量。
    pub colony: u32,
    /// 罐的停机原因。
    pub vat_stall: Option<VatStall>,
    /// 实验室停机原因。
    pub lab_stall: Option<StallReason>,
    /// 是否有尚未交付的实验。
    pub busy: bool,
    /// 已登记等位基因数与总数。
    pub bank: (u32, u32),
    /// 至少登记了 1 个等位基因的关键位点数。
    pub bank_loci_covered: u32,
    /// 基因表关键位点总数。
    pub bank_loci_total: u32,
    /// 培养—取样—注入—驯化—入库里程碑状态。
    pub milestones: CultureMilestones,
    /// 产出的个体，按交付顺序排列。
    pub genomes: Vec<Genome>,
    /// 与 `genomes` 一一对应的性别，蜂王为真。
    pub female: Vec<bool>,
    /// 当前选中的注入目标（位点，性状）。
    pub target: Option<(String, String)>,
    /// 可取库存，不含已开工投入。
    pub stock: BTreeMap<String, u32>,
    /// 累计耗电，瓦毫秒。
    pub energy: u64,
    /// 上次喂入的供电状态。
    pub powered: bool,
    /// 终端旁接着的部件。
    pub parts: Vec<Part>,
    /// 各位点在模板草稿里选了什么。
    pub draft: Vec<(String, Option<String>)>,
    /// 是否已刻录出品系模板。
    pub template: bool,
    /// 等宿主答复的邻格读取。
    pub requests: Vec<WorldRequest>,
}
impl WorldRequests for CultureView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}
/// 整站向电网要的功率（暂定）：一台燃料炉带得动。罐与实验台内部仍按各自的瓦数结算。
const GRID_DEMAND: u64 = 16;

impl Powered for CultureView {
    fn demand_per_s(&self) -> u64 {
        GRID_DEMAND
    }

    fn powered(&self) -> bool {
        self.powered
    }
}
