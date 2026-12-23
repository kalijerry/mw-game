//! 生物设备的运行读数。
use mw_genome::Genome;
use mw_husbandry::Trough;
use std::collections::BTreeMap;

/// 生物设备运行读数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HusbandrySnapshot {
    /// 未消耗的饲料。
    pub feed: Trough,
    /// 当前家畜的稳定标识。
    pub adult: Option<String>,
    /// 剩余培养基微份。
    pub medium: u32,
    /// 模拟舱累计用能，毫单位。
    pub energy: u64,
    /// 已支付周期的有效进度，毫秒。
    pub progress: u64,
    /// 站点是否工业蜂场；不经站点宿主时恒为否。
    pub industrial: bool,
    /// 木蜂箱里还没失效的蜂框物品标识。
    pub frames: Vec<String>,
    /// 蜂王剩余周期数。
    pub life: u32,
    /// 可用于下一代的遗传记录，按出生顺序，true 表示母蜂。
    pub offspring: Vec<(bool, Genome)>,
    /// 产物列表。
    pub outputs: BTreeMap<String, u32>,
    /// 已扣除库存与预留的可用空间。
    pub free: u32,
    /// 下一批家畜产物的时刻，缺饲料或空间时为空。
    pub pen_due: Option<u64>,
    /// 模拟舱是否因供电、培养基或空间暂停。
    pub pod_stalled: bool,
    /// 工业蜂场读数。
    pub apiary: crate::ApiaryReadout,
    /// 场地现在的气候（温度档、湿度档）。
    pub climate: (u8, u8),
    /// 场地里记着的近旁方块（突变条件要找的那几种）。
    pub near: Vec<String>,
    /// 场地储罐里的乙醇，微份。
    pub tank_ethanol_micro: u32,
    /// 站点等宿主答复的世界读请求；不经站点宿主时恒为空。
    pub requests: Vec<mw_runtime::sites::world_link::WorldRequest>,
}

impl HusbandrySnapshot {
    /// 任一蜂箱里有蜂王。
    pub(crate) fn life_any(&self) -> bool {
        self.life > 0 || self.apiary.life > 0
    }
}

impl crate::HusbandrySystem {
    pub(crate) fn readout(&self) -> HusbandrySnapshot {
        HusbandrySnapshot {
            feed: self.trough.clone(),
            adult: self.adult.map(|i| self.rules.animals[i].id.clone()),
            medium: self.medium,
            energy: self.energy,
            progress: self.progress,
            frames: self.frames.ids(self.now),
            industrial: false, // 站点宿主按箱型改写
            life: self.house.life_left(),
            offspring: self.offspring.clone(),
            outputs: self.outputs.clone(),
            free: self.free,
            pen_due: self.next_pen,
            pod_stalled: self.pod_stalled,
            apiary: self.apiary.readout(),
            climate: (self.site.climate.temp, self.site.climate.humid),
            near: self.site.near.iter().cloned().collect(),
            tank_ethanol_micro: self
                .site
                .tank
                .get("base:fluid_ethanol")
                .copied()
                .unwrap_or(0),
            requests: Vec::new(), // 站点填
        }
    }
}
