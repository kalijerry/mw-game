//! 岩体语义解耦谓词：保留 [`Palette::is_rock`] 既有 5 种基础岩不变，
//! 按雕刻、矿床宿主与植被宿主场景提供扩展判定。

use crate::palette::{BlockId, Palette};
use crate::v2_dispatch::CaveBlocksV2;

impl Palette {
    /// 可雕刻岩体：既有 5 种基础岩，加上可选新方块中的钙华岩、玄武岩柱、岩盐与红页岩。
    ///
    /// 晶洞外壳（`geode_rind`）、喷口烧结岩（`vent_sinter`）、晶簇、菌架与洞穴树根不可被雕刻。
    pub fn is_carvable_rock(&self, id: BlockId, opt: Option<&CaveBlocksV2>) -> bool {
        self.is_rock(id)
            || opt.is_some_and(|b| {
                [b.travertine, b.basalt_column, b.halite, b.red_shale]
                    .into_iter()
                    .flatten()
                    .any(|x| x == id)
            })
    }

    /// 矿床宿主岩体：与 `v1` 矿床语义严格一致，仅包含既有 5 种基础岩。
    pub fn is_ore_host(&self, id: BlockId) -> bool {
        self.is_rock(id)
    }

    /// 植被/菌类宿主方块：基础岩体、表土、粉砂，以及可选的钙华岩与洞穴树根。
    pub fn is_flora_host(&self, id: BlockId, opt: Option<&CaveBlocksV2>) -> bool {
        self.is_rock(id)
            || id == self.dirt
            || id == self.grass
            || id == self.decor.silt
            || opt.is_some_and(|b| b.travertine == Some(id) || b.cave_root == Some(id))
    }
}
