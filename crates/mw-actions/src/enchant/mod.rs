//! 铭刻附魔原子事务与历练发放规则，供单机与服务端共用。
//!
//! 全部校验与扣料经 `mw-enchant` 与 `mw-mod-player` 的 `PlayerStage` 原子执行：
//! 任一步骤失败则整笔拒绝，零扣料、零历练损失，且绝不静默丢弃携带 `ItemData` 的物品堆。

mod anvil_tx;
mod dig;
mod mining;
mod stride;
mod tx;
mod tx_disenchant;
mod tx_fuse;
mod tx_inscribe;
mod xp;

pub use anvil_tx::{preview_anvil_tx, AnvilPreview, AnvilRequest, AnvilTxError, RENAME_BASE_XP};
pub use dig::{plan_dig, DigState, DigTuning, DigWorld};
pub use mining::{
    greed_xp_bonus, is_silk_target, is_vein_target, ore_fortune_bonus, smelt_output,
    tool_wear_for_break,
};
pub use mw_enchant::{ResonanceSummary, RouteOffer};
pub use stride::{stride_blocks, stride_cells};
pub use tx::{
    preview_at, resonance_bounds, resonance_cube_cells, run_enchant, scan_table_resonance,
    EnchantOp, EnchantOutcome, SCAN_CELL_COUNT, SCAN_DY_MAX, SCAN_DY_MIN, SCAN_RADIUS_XZ,
};
pub use xp::{
    catalyst_item, first_craft_xp, furnace_delta_xp, furnace_pickup_xp, inv_counts, is_ore_block,
    mining_xp, mob_kill_xp, station_block, EnchantStation, XpTracker,
};
