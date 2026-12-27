//! 热线吃进和吐出的物品。

use mw_decay::Thickness;

/// 三种厚度的靶，与 [`Thickness::ALL`] 同序。
pub const TARGET_ITEMS: [&str; 3] = [
    "heavy_target_thin",
    "heavy_target_medium",
    "heavy_target_thick",
];
/// 其余物品：轻离子安瓿、中子源、打过的靶、稳定岛核素、长寿重核、核碎片。
pub const HOT_ITEMS: [&str; 6] = [
    "light_ion_ampoule",
    "neutron_capsule",
    "heavy_target_spent",
    "island_nuclide",
    "long_heavy_nuclide",
    "nuclide_shards",
];

/// 解析好的宿主编号。
#[derive(Clone, Copy, Debug)]
pub struct HotIds {
    pub(crate) targets: [u32; 3],
    pub(crate) ions: u32,
    pub(crate) neutrons: u32,
    pub(crate) spent: u32,
    pub(crate) island: u32,
    pub(crate) long: u32,
    pub(crate) shards: u32,
}

impl HotIds {
    /// 把稳定键名换成宿主编号；缺一样就整条线都不开工。
    pub fn resolve(item: impl Fn(&str) -> Option<u32>) -> Option<Self> {
        let [a, b, c] = TARGET_ITEMS;
        let [ions, neutrons, spent, island, long, shards] = HOT_ITEMS;
        Some(Self {
            targets: [item(a)?, item(b)?, item(c)?],
            ions: item(ions)?,
            neutrons: item(neutrons)?,
            spent: item(spent)?,
            island: item(island)?,
            long: item(long)?,
            shards: item(shards)?,
        })
    }

    pub(crate) fn target(&self, thickness: Thickness) -> u32 {
        self.targets[thickness as usize]
    }
}

/// 一块打过的靶按厚度返还几件废靶。
pub(crate) fn spent_count(thickness: Thickness) -> u32 {
    [1, 3, 6][thickness as usize]
}
