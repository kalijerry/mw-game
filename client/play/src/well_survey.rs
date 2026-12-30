//! 井位勘测表：手持右键读出脚下原油储层的深度、压力和该用的钻具。
//!
//! 藏况只由世界种子决定，本机直接算，不改世界也不问服务端。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_factory_host::{survey_oil, WellBit, WellMud};
use mw_player::{FrameInput, Hit};

impl VoxelGame {
    /// 返回右键是否已有去处。
    pub(crate) fn pick_well_survey(
        &mut self,
        input: &FrameInput,
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if held.is_none_or(|d| d.key != "well_gauge") {
            return false;
        }
        let Some(hit) = target.filter(|_| input.use_pressed) else {
            return false;
        };
        notes.push(match survey_oil(self.land_seed(), hit.cell.x, hit.cell.z) {
            None => crate::i18n::tr_args("play.well.no_oil", &[]),
            Some(survey) => {
                let bit = match survey.bit() {
                    WellBit::Soft => "play.well.bit_soft",
                    WellBit::Medium => "play.well.bit_medium",
                    WellBit::Hard => "play.well.bit_hard",
                };
                let mud = match survey.advised_mud() {
                    WellMud::Light => "play.well.mud_light",
                    WellMud::Heavy => "play.well.mud_heavy",
                };
                crate::i18n::tr_args(
                    "play.well.survey",
                    &[
                        ("depth", &survey.depth.to_string()),
                        ("pressure", &survey.pressure.to_string()),
                        ("bit", &crate::i18n::tr_args(bit, &[])),
                        ("mud", &crate::i18n::tr_args(mud, &[])),
                    ],
                )
            }
        });
        true
    }
}
