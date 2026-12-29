//! 穿戴中的饰品对玩法的影响。数值规则在 `mw-gear`，这里只把结果交给玩家移动和生命。

use crate::{Survival, VoxelGame};
use mw_items::tools_utility_blocks_later::{
    GLIDER_FALL_MILLI_PER_SEC, GLIDER_FORWARD_MILLI_PER_SEC,
};

/// 滑翔翼的（下落，水平）速度，格每秒。
const GLIDE: (f32, f32) = (
    GLIDER_FALL_MILLI_PER_SEC as f32 / 1000.0,
    GLIDER_FORWARD_MILLI_PER_SEC as f32 / 1000.0,
);

impl VoxelGame {
    /// 按当前饰品设置移动倍率，每帧在玩家移动之前调用。
    pub(crate) fn wear_effects(&mut self, survival: Option<&Survival<'_>>) {
        let eat_scale = if self.life.hunger.is_eating() {
            crate::hunger::EATING_SPEED_SCALE
        } else {
            1.0
        };
        let meals = self.nutrition().buffs;
        let dig = survival.map_or(1000, |s| s.inv.loadout(s.items).dig_efficiency(1000));
        self.player.cfg.mine_scale = meals.mine_factor() * dig as f32 / 1000.0;
        self.player.cfg.gear_scale = survival
            .map_or(1.0, |s| s.inv.loadout(s.items).speed(1000) as f32 / 1000.0)
            * eat_scale
            * meals.speed_factor();
        let stock = mw_player::PlayerConfig::default().step_height;
        self.player.cfg.step_height = match survival {
            Some(s) if s.inv.armor_steps_up(s.items) => 1.05,
            _ => stock,
        };
        self.player.cfg.glide = survival
            .and_then(|s| s.inv.held().map(|h| s.items.get(h.item).key == "glider"))
            .and_then(|held| held.then_some(GLIDE));
        self.player.cfg.aero_glide = self.has_usable_aero_glider(survival);
        let stock = mw_player::PlayerConfig::default();
        let firm = survival.is_some_and(|s| s.inv.loadout(s.items).sure_footed());
        let plain = mw_player::SurfaceFeel {
            accel: 1.0,
            friction: 1.0,
            speed: 1.0,
        };
        self.player.cfg.ice = if firm { plain } else { stock.ice };
        self.player.cfg.mud = if firm { plain } else { stock.mud };
        self.omni_effects(survival);
        #[cfg(feature = "factory")]
        if survival.is_some_and(|s| s.inv.loadout(s.items).shielded()) {
            self.life.shield.get_or_insert_with(Default::default);
        } else {
            self.life.shield = None;
        }
        #[cfg(feature = "factory")]
        if survival.is_some_and(|s| s.inv.loadout(s.items).nourished()) {
            self.life.nourish.get_or_insert_with(Default::default);
        } else {
            self.life.nourish = None;
        }
        let bonus = survival.map_or(0, |s| s.inv.loadout(s.items).reach_bonus());
        self.player.cfg.reach = mw_player::PlayerConfig::default().reach + bonus as f32;
        let base_air = self.life.dom.vitals.config().max_air_ms;
        self.life.max_air_ms =
            survival.map_or(base_air, |s| s.inv.loadout(s.items).breath_ms(base_air));
        self.life.fire_resist = survival.map_or(0, |s| s.inv.loadout(s.items).fire_resist());
        self.life.armor = survival.map_or_else(Default::default, |s| s.inv.armor_stats(s.items));
        self.refresh_enchant_effects(survival);
    }
}
