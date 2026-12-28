//! 农耕准星文字：作物的阶段与性状、耕地的养分提示。规则在 `mw-mod-farm`，联机远程读数也用它。

use crate::look_extra::LookLine;
use crate::packs::farm_data::FARMLAND_BLOCK;
use mw_crops::{Block as CropBlock, PlotState, Traits};
use mw_mod_farm::host::FieldCrop;
use mw_mod_farm::CellView;

pub(crate) use mw_mod_farm::host::crop_stage_of;

/// 按农田读数格式化准星文字，供本机和远端快照共用。
pub fn format_look(
    cell: &CellView,
    crop: Option<&FieldCrop>,
    block_id: &str,
    traits: Option<Traits>,
) -> Vec<LookLine> {
    let is_crop = crop_stage_of(block_id).is_some();
    let nutrient_s = cell.nutrient.to_string();
    let mut lines = vec![LookLine::brief(crate::i18n::tr_args(
        "play.farm.nutrient",
        &[("value", &nutrient_s)],
    ))];
    if let Some(state) = &cell.state {
        let id = crop.map_or("wheat", |c| c.id);
        let name = crate::i18n::tr(&format!("play.farm.crop.{id}"));
        let name = [("name", name.as_str())];
        let status = match state {
            PlotState::Mature => crate::i18n::tr_args("play.farm.crop_mature", &name),
            PlotState::Growing { stage, .. } => {
                let max = crop.map_or(4, |c| c.stages).to_string();
                let stage = stage.to_string();
                let args = [name[0], ("stage", stage.as_str()), ("max", max.as_str())];
                crate::i18n::tr_args("play.farm.crop_stage", &args)
            }
            PlotState::Blocked(CropBlock::Dry) => crate::i18n::tr_args("play.farm.crop_dry", &name),
            PlotState::Blocked(CropBlock::Dark) => {
                crate::i18n::tr_args("play.farm.crop_dark", &name)
            }
            PlotState::Blocked(CropBlock::Climate(_)) => {
                crate::i18n::tr_args("play.farm.crop_climate", &name)
            }
            PlotState::Blocked(CropBlock::Nutrient { .. }) => {
                crate::i18n::tr_args("play.farm.crop_nutrient", &name)
            }
            PlotState::Blocked(CropBlock::Substrate(s)) => {
                let args = [name[0], ("substrate", s.as_str())];
                crate::i18n::tr_args("play.farm.crop_substrate", &args)
            }
        };
        lines.insert(0, LookLine::brief(status));
        if let Some(t) = traits {
            let [growth, fruit, resist] = [t.growth, t.fruit, t.resist].map(|v| v.to_string());
            let args = [
                ("growth", growth.as_str()),
                ("fruit", fruit.as_str()),
                ("resist", resist.as_str()),
            ];
            lines.push(LookLine::detail(crate::i18n::tr_args(
                "play.farm.traits",
                &args,
            )));
        }
    } else if !is_crop && block_id == FARMLAND_BLOCK {
        lines.push(LookLine::detail(crate::i18n::tr("play.farm.plant_hint")));
    }
    lines
}
