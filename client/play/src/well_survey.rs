//! 井位勘测表：手持右键读出脚下原油储层的深度、压力和该用的钻具。
//!
//! 藏况只由世界种子决定，本机直接算，不改世界也不问服务端。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_fluidfield::reservoir::{Bit, Mud, Reservoir};
use mw_fluidfield::FieldMap;
use mw_player::{FrameInput, FrameOutput};
use mw_worldgen::LatticeFields;

impl VoxelGame {
    /// 返回右键是否已有去处。
    pub(crate) fn pick_well_survey(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if held.is_none_or(|d| d.key != "well_gauge") {
            return false;
        }
        let Some(hit) = out.target.filter(|_| input.use_pressed) else {
            return false;
        };
        let field = LatticeFields::new(self.land_seed())
            .field_at(hit.cell.x, hit.cell.z)
            .filter(|f| f.fluid == "crude_oil");
        notes.push(match field {
            None => crate::i18n::tr_args("play.well.no_oil", &[]),
            Some(field) => {
                let res = Reservoir::of(&field);
                let bit = match res.bit() {
                    Bit::Soft => "play.well.bit_soft",
                    Bit::Medium => "play.well.bit_medium",
                    Bit::Hard => "play.well.bit_hard",
                };
                let mud = match res.advised_mud() {
                    Mud::Light => "play.well.mud_light",
                    Mud::Heavy => "play.well.mud_heavy",
                };
                crate::i18n::tr_args(
                    "play.well.survey",
                    &[
                        ("depth", &res.depth.to_string()),
                        ("pressure", &res.pressure.to_string()),
                        ("bit", &crate::i18n::tr_args(bit, &[])),
                        ("mud", &crate::i18n::tr_args(mud, &[])),
                    ],
                )
            }
        });
        true
    }
}
