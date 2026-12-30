//! 纯底座农耕与堆肥的远端输入转发（不依赖 `farm` 可选特性）。
//!
//! 当手持锄头、骨粉、基础作物种子、树苗、海带、发光浆果、树干木耳或右键堆肥桶/浆果丛/成熟作物时，
//! 转发为 `RemoteCmd::ToolUse`（或拖动时的 `FarmSweep`），实际规则与扣除全部由权威端裁决。

use super::RemoteCmd;
use crate::survival::Survival;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput, UseAction};
use mw_world::{BlockPos, BlockRegistry, AIR};

fn is_hoe(key: &str) -> bool {
    matches!(
        key,
        "wooden_hoe" | "stone_hoe" | "copper_hoe" | "bronze_hoe" | "iron_hoe"
    )
}

fn is_tillable(name: &str) -> bool {
    matches!(
        name,
        "base:dirt" | "base:grass" | "base:mycelium" | "base:topsoil_loam"
    ) || name.starts_with("base:biome_surface_")
}

fn is_soil(name: &str) -> bool {
    matches!(
        name,
        "base:dirt" | "base:grass" | "base:moss_block" | "base:mycelium" | "base:topsoil_loam"
    ) || name.starts_with("base:biome_surface_")
}

fn is_base_crop_seed(key: &str) -> bool {
    matches!(
        key,
        "seed_wheat" | "seed_carrot" | "seed_potato" | "seed_beet" | "seed_pumpkin" | "seed_melon"
    )
}

fn is_bone_mealable(name: &str) -> bool {
    name.starts_with("base:sapling_")
        || name.starts_with("base:crop_")
        || matches!(
            name,
            "base:wild_berry_bush_picked"
                | "base:glow_berry_vine"
                | "base:trunk_fungus"
                | "base:flora_kelp"
                | "base:grass"
                | "base:moss_block"
                | "base:cactus"
        )
}

fn compostable(key: &str) -> bool {
    mw_mod_voxel_sim::compost_chance_permille(key).is_some()
}

impl VoxelGame {
    /// 转发农耕（含 `farm` 开启时的原有逻辑）以及纯底座的骨粉、堆肥桶、锄地、种植与采摘右键。
    pub(crate) fn pick_remote_base_farming(
        &mut self,
        input: &FrameInput,
        out: &mut FrameOutput,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        #[cfg(feature = "farm")]
        if self.pick_remote_farm(input, out, survival) {
            self.warn_remote_wear(survival, notes);
            return true;
        }
        let _ = notes;
        let Some(hit) = out.target.filter(|_| input.use_pressed || input.use_held) else {
            return false;
        };
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let swept = !input.use_pressed;
        if swept && (self.swept == Some(pos) || matches!(out.action, Some(UseAction::Place(_)))) {
            return false;
        }
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item).key.clone()));
        let Some(name) = self
            .block(pos)
            .and_then(|b| self.registry.def(b))
            .map(|d| d.name.clone())
        else {
            return false;
        };
        if name == "base:composter" && !held.as_deref().is_some_and(compostable) {
            // 桶还有机器窗口：空手或拿着不能堆肥的东西时不占掉这一下。腐熟了权威端照样收取；
            // 用扫过那一类命令，没腐熟被拒时不弹提示。
            if input.use_pressed {
                let at = [pos.x, pos.y, pos.z];
                self.push_remote_use(RemoteCmd::FarmSweep { pos: at });
            }
            return false;
        }
        let above_air = self.block(pos.offset([0, 1, 0])) == Some(AIR);
        let below_air = self.block(pos.offset([0, -1, 0])) == Some(AIR);
        let hit_use = match name.as_str() {
            "base:composter" => input.use_pressed,
            "base:wild_berry_bush" | "base:glow_berry_vine_lit" => input.use_pressed,
            n if n.starts_with("base:crop_") && n.ends_with("_s4") => input.use_pressed,
            _ => false,
        } || match held.as_deref() {
            Some("bone_meal") => input.use_pressed && is_bone_mealable(&name),
            Some(k) if is_hoe(k) => is_tillable(&name) && above_air,
            Some(k) if is_base_crop_seed(k) => name == "base:farmland" && above_air,
            Some("seed_cane" | "seed_bamboo") => {
                (is_soil(&name) || matches!(name.as_str(), "base:sand" | "base:red_sand"))
                    && above_air
            }
            Some("kelp") => input.use_pressed && name != "base:water",
            Some("glow_berry") => input.use_pressed && below_air,
            Some("trunk_fungus") => input.use_pressed && name.starts_with("base:log") && above_air,
            Some(k) if k.starts_with("sapling_") => is_soil(&name) && above_air,
            _ => false,
        };
        if !hit_use {
            return false;
        }
        let at = [pos.x, pos.y, pos.z];
        self.push_remote_use(if !swept {
            RemoteCmd::ToolUse { pos: at }
        } else {
            RemoteCmd::FarmSweep { pos: at }
        });
        self.swept = Some(pos);
        out.action = None;
        true
    }
}
