//! 铭刻附魔纯规则库：词条目录、词条共鸣、环境共鸣阵扫描、确定性三路线预览、
//! 融合/拓印/祛魔计划校验、`ench.v1` 二进制编解码与只读外部加值钩子。
//!
//! 约束：零项目依赖、零外部依赖，纯整数与千分比定点数运算；
//! 不依赖浮点、墙钟、线程或玩法包（与魔法谐质超限正交解耦）。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod anvil;
pub mod catalog;
pub mod codec;
mod error;
mod hooks;
pub mod loot_filter;
pub mod loot_filter_codec;
pub mod modifiers;
mod modifiers_combat;
pub mod ops;
mod ops_disenchant;
pub mod reforge;
mod reforge_pool;
pub mod resonance;
pub mod rng;
pub mod runtime;
mod runtime_combat;
pub mod runtime_effects;
pub mod salvage;
pub mod salvage_table_codec;
pub mod synergy;
pub mod types;

pub use anvil::{
    combine_repair, material_repair, prior_work_penalty, validate_custom_name, AnvilError,
    RepairPlan, COMBINE_BASE_XP, COMBINE_BONUS_PERCENT, MATERIAL_REPAIR_BASE_XP,
    MATERIAL_REPAIR_PERCENT, MAX_CUSTOM_NAME_CHARS,
};
pub use catalog::{
    base_xp_value, curse_count, find_enchant, is_curse, regular_count, EnchantDef, CATALOG,
};
pub use codec::{decode_ench, encode_ench};
pub use loot_filter::{
    classify_loot, partition_loot, FilterRule, LootCandidate, LootCategory, LootFilterPolicy,
    LootPartition, Rarity, SortAction,
};
pub use loot_filter_codec::{
    decode_filter_policy, encode_filter_policy, validate_filter_policy, validate_filter_rule,
    LOOT_FILTER_CODEC_VERSION, LOOT_FILTER_MAGIC, MAX_FILTER_RULES, MAX_POLICY_BYTES,
};
pub use modifiers::{
    apply_external_bonuses, fortune_bonus_count, is_enchant_active, summarize_armor,
    summarize_tool, summarize_weapon, unbreaking_skips_wear, ArmorEnchantMod, EnchantView,
    ExternalBonuses, ToolEnchantMod, WeaponEnchantMod, RESUME_AT_PERMILLE, SUSPEND_BELOW_PERMILLE,
};
pub use ops::{
    base_capacity, cost_extract_scroll, cost_imprint, cost_inscribe, cost_purify_curse,
    cost_reroll, cost_transfer, cost_upgrade, effective_capacity, plan_cleanse, plan_extract,
    plan_imprint, plan_inscribe, plan_transfer, plan_upgrade, refund_cleanse, used_capacity,
    validate_state, CleansePlan, ExtractPlan, ImprintPlan, InscribePlan, TransferPlan, UpgradePlan,
};
pub use reforge::{
    execute_reforge, max_level_chance_permille, preview_reforge_pool, reforge_cost, ReforgeError,
    ReforgePoolEntry, ReforgePreview, ReforgeRequest, ReforgeResult, BASE_POOL_WEIGHT,
    MAX_LOCKED_ENTRIES, PREFERRED_LINEAGE_WEIGHT, REFORGE_PITY_THRESHOLD,
};
pub use resonance::{
    catalyst_info, normalize_block_base, scan_resonance, CatalystStat, ResonanceSummary, COUNT_CAP,
    SCAN_CELL_COUNT, SCAN_DY_MAX, SCAN_DY_MIN, SCAN_RADIUS_XZ,
};
pub use rng::{fnv1a64, generate_preview, PreviewSeed, RouteKind, RouteOffer, SplitMix64};
pub use runtime::{
    ArmorRuntimeState, TempBlockEntry, TempBlockTracker, ToolRuntimeState, GREED_EXHAUST_COST,
    MOLTEN_FREE_WEAR_INTERVAL, OVERHEAT_DURATION_MS, OVERHEAT_GAP_MS, OVERHEAT_SPEED_PERMILLE,
    OVERHEAT_STREAK_LIMIT, TEMP_BLOCK_TTL_MS, THORN_COOLDOWN_MS, THORN_SHOCK_DAMAGE_PERMILLE,
    THORN_SHOCK_RADIUS, WIND_GLIDE_FALL_CAP_MM_S, WIND_GLIDE_SAFE_FALL_BONUS,
};
pub use runtime_effects::{
    apply_feather_drop_damage, apply_magma_damage, area_work_offsets, crossbow_reload_ms,
    effective_mine_speed_permille, effective_mine_speed_with_aqua_dig, plunder_extra_drops,
    stride_offsets, sweep_damage_permille, thorn_shock_pulse_damage, vein_chain_bfs,
    ward_damage_after, weapon_damage_with_enchants, xp_mend_repair, WardKind, BASE_SWEEP_PERMILLE,
    MEND_WEAR_PER_XP, WARD_MAX_PERMILLE, WARD_PER_LEVEL_PERMILLE,
};
pub use salvage::{
    plan_batch_salvage, salvaged_essence_per_unit, salvaged_material_per_unit,
    salvaged_xp_per_unit, MaterialYield, SalvageSpec, SalvageSummary,
    MAX_SALVAGE_MATERIAL_PERMILLE, SALVAGE_MATERIAL_RATE_PERMILLE,
};
pub use salvage_table_codec::{
    decode_salvage_table, encode_salvage_table, validate_salvage_table, SalvageRecycleRule,
    SalvageRecycleTable, MAX_SALVAGE_RULES, MAX_SALVAGE_TABLE_BYTES, SALVAGE_TABLE_CODEC_VERSION,
    SALVAGE_TABLE_MAGIC,
};
pub use synergy::{
    active_synergies, active_synergies_across, has_synergy, SynergyDef, SynergyId, SYNERGIES,
};
pub use types::{
    EnchantData, EnchantEntry, EnchantError, Lineage, MutexGroup, TargetKind, TargetMask,
    BASE_CAP_ARMOR, BASE_CAP_TOOL, ENCH_DATA_KEY, ENCH_VERSION, MAX_CURSE_ENTRIES, MAX_IMPRINTS,
    MAX_REGULAR_ENTRIES, MAX_VEIN_CHAIN,
};
