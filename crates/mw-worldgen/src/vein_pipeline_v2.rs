//! 顶层 `version = 2` 矿脉阶段装配器。
//!
//! 职责单一：仅管理矿脉阶段的挂载与替换，不触碰 `v2_dispatch.rs`（地下洞穴 pass），
//! 也不影响默认 `GENERATOR_VERSION = 1` 的 [`crate::generator::WorldGen::standard`] 路径。

use crate::generator::WorldGen;
use crate::vein_clues::{VeinClueStage, VEIN_CLUE_STAGE_NAME};
use crate::vein_flora_clues::{VeinFloraClueStage, VEIN_FLORA_CLUE_STAGE_NAME};
use crate::vein_stage::VeinStageV2;

/// `version = 2` 矿脉阶段名称。
pub const VEIN_STAGE_V2_NAME: &str = "veins-v2";

/// 将 `gen` 中的旧版 `"ores"` 阶段替换为 [`VeinStageV2`]，并挂载地表线索与指示植物阶段。
///
/// 若阶段表不存在 `"ores"`，则追加到末尾。
pub fn mount_veins_v2(gen: &mut WorldGen) {
    if let Some(idx) = gen.stages.iter().position(|s| s.name() == "ores") {
        gen.stages[idx] = Box::new(VeinStageV2::new());
    } else {
        gen.stages.push(Box::new(VeinStageV2::new()));
    }
    if !gen.stages.iter().any(|s| s.name() == VEIN_CLUE_STAGE_NAME) {
        gen.insert_after("decor", Box::new(VeinClueStage::new()));
    }
    if !gen
        .stages
        .iter()
        .any(|s| s.name() == VEIN_FLORA_CLUE_STAGE_NAME)
    {
        gen.insert_after(VEIN_CLUE_STAGE_NAME, Box::new(VeinFloraClueStage::new()));
    }
}

/// 返回生成器当前是否已挂载 `veins-v2` 阶段。
pub fn has_veins_v2(gen: &WorldGen) -> bool {
    gen.stages.iter().any(|s| s.name() == VEIN_STAGE_V2_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::digest;
    use crate::palette::Palette;
    use mw_world::{ChunkPos, Registry};

    #[test]
    fn mount_replaces_ores_without_touching_v1_standard() {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let v1 = WorldGen::standard(42, palette.clone());
        let v2 = WorldGen::standard_v2_veins(42, palette);
        assert!(!has_veins_v2(&v1));
        assert!(has_veins_v2(&v2));
        assert!(v1.stage_names().contains(&"ores"));
        assert!(!v1.stage_names().contains(&VEIN_CLUE_STAGE_NAME));
        assert!(!v1.stage_names().contains(&VEIN_FLORA_CLUE_STAGE_NAME));
        assert!(!v2.stage_names().contains(&"ores"));
        assert!(v2.stage_names().contains(&VEIN_CLUE_STAGE_NAME));
        assert!(v2.stage_names().contains(&VEIN_FLORA_CLUE_STAGE_NAME));
        // 同一区块在默认 v1 下多次生成摘要稳定。
        let p = ChunkPos::new(0, 2, 0);
        assert_eq!(digest(&v1.chunk(p)), digest(&v1.chunk(p)));
    }
}
