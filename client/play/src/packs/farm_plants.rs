//! 农耕准星文字：树苗与自然植物的生长状态。规则在 `mw-mod-farm`。

use crate::look_extra::LookLine;
use mw_mod_farm::host::{is_sapling_block, FarmHost, PlantBlock, WildPlantKind, SAPLING_STAGES};
use mw_world::BlockPos;

/// 准星查看树苗或自然植物时的状态文案。
pub(crate) fn look_plant(host: &FarmHost, pos: BlockPos, block_id: &str) -> Vec<LookLine> {
    if is_sapling_block(block_id) {
        let Some(state) = host.sapling(pos) else {
            return Vec::new();
        };
        let line = match state.blocked {
            Some(PlantBlock::Dark) => crate::i18n::tr("play.farm.sapling_dark"),
            Some(PlantBlock::Space) => crate::i18n::tr("play.farm.sapling_space"),
            _ => {
                let stage = (state.stage + 1).min(SAPLING_STAGES).to_string();
                let max = SAPLING_STAGES.to_string();
                crate::i18n::tr_args(
                    "play.farm.sapling_stage",
                    &[("stage", &stage), ("max", &max)],
                )
            }
        };
        let mut lines = vec![LookLine::brief(line)];
        if state.blocked != Some(PlantBlock::Dark) {
            lines.push(LookLine::detail(crate::i18n::tr(
                "play.farm.sapling_compost_hint",
            )));
        }
        return lines;
    }
    if WildPlantKind::from_block(block_id).is_some() {
        let line = match host.wild_plant(pos) {
            Some(state) => match state.blocked {
                Some(PlantBlock::Dark) => crate::i18n::tr("play.farm.plant_dark"),
                Some(PlantBlock::Space) => crate::i18n::tr("play.farm.plant_space"),
                Some(PlantBlock::Dry) => crate::i18n::tr("play.farm.plant_dry"),
                _ => {
                    let max = state.max_height.to_string();
                    crate::i18n::tr_args("play.farm.plant_growing", &[("max", &max)])
                }
            },
            None => crate::i18n::tr("play.farm.plant_mature"),
        };
        return vec![LookLine::brief(line)];
    }
    Vec::new()
}
