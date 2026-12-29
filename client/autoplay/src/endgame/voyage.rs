//! 跃迁门点亮后的首航流程（对齐 `crates/mw-endgame/src/warp_gate/voyage.rs` 与 `endgame:voyage`）。

use super::STAR_CORE_FUEL;
use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

/// 记录首航完成的任务标识。
pub const VOYAGE_QUEST: &str = "endgame:voyage";
/// 宿主通过 `network/src/authority/quest/gate.rs` 上报的远航信号键。
pub const VOYAGE_SIGNAL: &str = "gate:voyage";
/// 单趟首航消耗的星核燃料份数。
pub const VOYAGE_FUEL_REQUIRED: u32 = 1;
/// 单趟首航在五档供电下的耗时（毫秒）。
pub const VOYAGE_DURATION_MS: u64 = 60_000;
/// 0 级首航合同要带走的货（与 `mw_endgame::warp_gate::voyage::contract(0)` 一致）。
pub const VOYAGE_CONTRACT_0: &[(&str, u32)] = &[("plate_steel", 64), ("profile_aluminum", 32)];
/// 首航出发后最多等待的游戏秒数（含 60 秒航程与任务书拍子延迟）。
const VOYAGE_WAIT_SECS: u32 = 120;

impl Bot {
    /// 跃迁门点亮后，装入首航合同货与 1 份星核燃料，等待 `endgame:voyage` 完成。
    pub fn run_first_gate_voyage(&mut self, gate_pos: BlockPos, depth: u32) -> Result<(), Stuck> {
        for &(item, count) in VOYAGE_CONTRACT_0 {
            self.obtain(item, count, depth + 1)?;
            self.feed(gate_pos, item, count)?;
        }
        self.obtain(STAR_CORE_FUEL, VOYAGE_FUEL_REQUIRED, depth + 1)?;
        self.feed(gate_pos, STAR_CORE_FUEL, VOYAGE_FUEL_REQUIRED)?;
        for _ in 0..VOYAGE_WAIT_SECS {
            self.wait(1.0);
            if self
                .quest_rounds(&[VOYAGE_QUEST])
                .is_ok_and(|rounds| rounds.first().copied().unwrap_or(0) > 0)
            {
                return Ok(());
            }
        }
        Err(format!(
            "首航等待 {VOYAGE_WAIT_SECS} 秒仍未完成（{VOYAGE_QUEST}）"
        ))
    }
}
