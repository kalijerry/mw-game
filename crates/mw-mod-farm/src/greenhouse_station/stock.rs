//! 温室站点的出货与收货：小麦种子与温室模块。
use super::GreenhouseView;
use mw_crops::bio_cls_module_later::GreenhouseModule;
use mw_runtime::sites::world_link::Stocked;

/// 露天农田认的种子物品与对应作物。
pub(super) const FIELD_SEED: &str = "seed_wheat";
pub(super) const FIELD_CROP: &str = "base:crop_wheat";
/// 暂定：一次最多收这么多粒。
pub(super) const SEED_ROOM: u64 = 64;
/// 暂定：每种收获物在温室里留一件供取种，多出的出货。
const KEEP: u64 = 1;

/// 模块物品名与 `gh_module` 命令里的种类。
const MODULES: [(&str, &str); 2] = [
    ("greenhouse_module_growth_t3", "growth"),
    ("greenhouse_module_harvest_t4", "harvest"),
];

pub(super) fn module_kind(item: &str) -> Option<&'static str> {
    MODULES.iter().find(|m| m.0 == item).map(|m| m.1)
}

pub(super) fn module_item(kind: &str) -> Option<&'static str> {
    MODULES.iter().find(|m| m.1 == kind).map(|m| m.0)
}

impl GreenhouseView {
    /// 还装得下几个这种模块。
    fn module_room(&self, kind: &str) -> u64 {
        let fitted = self.farm.modules;
        match kind {
            "growth" => u64::from(
                GreenhouseModule::Growth
                    .max_count()
                    .saturating_sub(fitted.growth),
            ),
            _ => u64::from(self.farm.tier >= 4 && !fitted.harvest),
        }
    }
}

impl Stocked for GreenhouseView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.farm
            .outputs
            .iter()
            .filter_map(|(k, &n)| {
                let name = k.strip_prefix("base:").unwrap_or(k);
                let whole = name.starts_with("seed_") || module_kind(name).is_some();
                let keep = if whole { 0 } else { KEEP };
                (n > keep).then(|| (name.into(), n - keep))
            })
            .collect()
    }
    fn accepts(&self, item: &str) -> u64 {
        if item == FIELD_SEED {
            SEED_ROOM
        } else {
            module_kind(item).map_or(0, |kind| self.module_room(kind))
        }
    }
    // 装着的模块和没搬走的收成，拆掉控制器时一起掉出来。
    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.stock();
        let fitted = self.farm.modules;
        for (item, kind) in MODULES {
            let n = match kind {
                "growth" => u64::from(fitted.growth),
                _ => u64::from(fitted.harvest),
            };
            if n > 0 {
                held.push((item.into(), n));
            }
        }
        held
    }
}
