//! 铭刻附魔在物品层的薄接入：`ench.v1` 读写校验与玩家历练进度 [`PlayerProgress`]。

use crate::armor::ArmorSlot;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use serde::{Deserialize, Serialize};

pub use mw_enchant::{
    active_synergies, apply_feather_drop_damage, apply_magma_damage, area_work_offsets,
    cost_reroll, crossbow_reload_ms, decode_ench, effective_mine_speed_permille,
    effective_mine_speed_with_aqua_dig, encode_ench, find_enchant, fortune_bonus_count,
    has_synergy, is_enchant_active, plan_cleanse, plan_extract, plan_imprint, plan_transfer,
    plan_upgrade, plunder_extra_drops, preview_reforge_pool, stride_offsets, summarize_armor,
    summarize_tool, summarize_weapon, sweep_damage_permille, thorn_shock_pulse_damage,
    unbreaking_skips_wear, validate_state, vein_chain_bfs, ward_damage_after,
    weapon_damage_with_enchants, xp_mend_repair, ArmorEnchantMod, ArmorRuntimeState, EnchantData,
    EnchantEntry, EnchantError, Lineage, ReforgeError, ReforgePoolEntry, ReforgePreview,
    ReforgeRequest, RouteKind, SynergyId, TargetKind, TempBlockEntry, TempBlockTracker,
    ToolEnchantMod, ToolRuntimeState, WardKind, WeaponEnchantMod, BASE_SWEEP_PERMILLE, COUNT_CAP,
    ENCH_DATA_KEY, ENCH_VERSION, GREED_EXHAUST_COST, MAX_IMPRINTS, MAX_LOCKED_ENTRIES,
    MOLTEN_FREE_WEAR_INTERVAL, OVERHEAT_DURATION_MS, OVERHEAT_GAP_MS, OVERHEAT_SPEED_PERMILLE,
    OVERHEAT_STREAK_LIMIT, REFORGE_PITY_THRESHOLD, SYNERGIES, TEMP_BLOCK_TTL_MS, THORN_COOLDOWN_MS,
    THORN_SHOCK_DAMAGE_PERMILLE, THORN_SHOCK_RADIUS, WIND_GLIDE_FALL_CAP_MM_S,
    WIND_GLIDE_SAFE_FALL_BONUS,
};

pub use mw_enchant::{active_synergies_across, effective_capacity, used_capacity};

/// 玩家历练与铭刻种子状态（单机与服务端共用，纯整数）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerProgress {
    /// 当前可消费的历练点数。
    #[serde(default)]
    pub xp: u64,
    /// 累计获得的历练总点数（仅增不减，用于成长反馈）。
    #[serde(default)]
    pub total_xp_earned: u64,
    /// 铭刻候选池推进序号；成功铭刻或付费重调时递增。
    #[serde(default)]
    pub ench_nonce: u64,
}

impl PlayerProgress {
    /// 是否为全零默认状态（存档时据此省略可选字段以保持旧档字节兼容）。
    pub const fn is_default(&self) -> bool {
        self.xp == 0 && self.total_xp_earned == 0 && self.ench_nonce == 0
    }

    /// 发放历练点数（饱和加法）。
    pub fn award_xp(&mut self, amount: u64) {
        self.xp = self.xp.saturating_add(amount);
        self.total_xp_earned = self.total_xp_earned.saturating_add(amount);
    }

    /// 扣除历练点数；余额不足时返回 `false` 且不修改余额。
    pub fn spend_xp(&mut self, cost: u64) -> bool {
        if self.xp < cost {
            return false;
        }
        self.xp -= cost;
        true
    }

    /// 推进铭刻候选池序号。
    pub fn bump_ench_nonce(&mut self) {
        self.ench_nonce = self.ench_nonce.saturating_add(1);
    }

    /// 仅用于界面成长反馈的派生等级（纯整数，无消费门槛）。
    ///
    /// 与 HUD 和权威规则共用 [`crate::xp_level::level_from_xp`] 分段递增历练曲线。
    pub fn display_level(&self) -> u32 {
        crate::xp_level::level_from_xp(self.total_xp_earned)
    }
}

impl ItemRegistry {
    /// 推导物品对应的铭刻目标类别（不可铭刻的物品返回 `None`）。
    ///
    /// 注：`blank_scroll`（`max_stack == 64`）仅作为铭刻输入目标类别，
    /// 写入 `ench.v1` 前须由调用方先转为 `inscribed_scroll`（`max_stack == 1`）。
    pub fn enchant_target(&self, item: ItemId) -> Option<TargetKind> {
        let def = self.get(item);
        match (def.tool.is_some(), def.weapon.is_some()) {
            (true, true) => return Some(TargetKind::ToolWeapon),
            (false, true) => return Some(TargetKind::Weapon),
            (true, false) => return Some(TargetKind::Tool),
            (false, false) => {}
        }
        if let Some(armor) = def.armor {
            return Some(match armor.slot {
                ArmorSlot::Head => TargetKind::ArmorHead,
                ArmorSlot::Chest => TargetKind::ArmorChest,
                ArmorSlot::Legs => TargetKind::ArmorLegs,
                ArmorSlot::Boots => TargetKind::ArmorBoots,
            });
        }
        if def.key == "fishing_rod" {
            return Some(TargetKind::Rod);
        }
        if matches!(def.key.as_str(), "bow" | "crossbow") {
            return Some(TargetKind::Weapon);
        }
        if matches!(def.key.as_str(), "blank_scroll" | "inscribed_scroll") {
            return Some(TargetKind::Scroll);
        }
        None
    }

    /// 判定该物品是否允许写入 `ench.v1` 附加数据（仅限 `max_stack == 1`）。
    pub fn can_enchant(&self, item: ItemId) -> bool {
        self.get(item).max_stack == 1
    }

    /// 读取物品堆上的 `ench.v1` 铭刻数据；无数据返回 `Ok(None)`。
    pub fn enchant_data(&self, stack: ItemStack) -> Result<Option<EnchantData>, EnchantError> {
        let Some(bytes) = self.entry(stack, ENCH_DATA_KEY) else {
            return Ok(None);
        };
        decode_ench(&bytes).map(Some)
    }

    /// 返回写入了 `ench.v1` 铭刻数据的新物品堆（原堆不变）。
    ///
    /// 拒绝可堆叠物品（`max_stack > 1`）以免产生堆叠碎片化；
    /// 传入 `None` 或空数据时移除 `ench.v1` 键。
    pub fn with_enchant(
        &self,
        stack: ItemStack,
        data: Option<&EnchantData>,
    ) -> Result<ItemStack, EnchantError> {
        if !self.can_enchant(stack.item) {
            return Err(EnchantError::StackableItemRejected);
        }
        let encoded = match data {
            None => None,
            Some(d) if d.is_empty() => None,
            Some(d) => Some(encode_ench(d)?),
        };
        Ok(self.with_entry(stack, ENCH_DATA_KEY, encoded))
    }
}
