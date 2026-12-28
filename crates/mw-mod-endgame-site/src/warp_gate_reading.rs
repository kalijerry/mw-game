//! 跃迁门对外的只读视图与通关事件。

use mw_endgame::endgame_cls_reward::Medal;
use mw_endgame::warp_gate::commission::Commission;
use mw_endgame::warp_gate::ring::Ring;
use mw_endgame::warp_gate::voyage::Voyage;
use mw_endgame::warp_gate::{Aids, WarpGateBlocked, WarpStep};
use mw_world::BlockPos;

/// 一座跃迁门核心的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarpGateReading {
    /// 环上各位置和四个工位。
    pub ring: Ring,
    /// 按眼下的工装和电网档位要申请的功率。
    pub demand: u64,
    /// 门周围摆着的工装。
    pub aids: Aids,
    /// 门口在等上环的扇区件数，按段型。
    pub waiting: [u8; 3],
    /// 远航合同进度。
    pub voyage: Voyage,
    /// 已装填星核燃料份数。
    pub fuel: u64,
    /// 眼下该走的一步；缺料或已激活时没有。
    pub step: Option<WarpStep>,
    /// 合环后的试点火与充能进度。
    pub commission: Commission,
    /// 门下有没有场缓冲器。
    pub buffered: bool,
    /// 首次激活完成时刻（游戏毫秒）。
    pub activated_at_ms: Option<u64>,
    /// 未能继续充能的原因（若已激活为 `AlreadyActivated`）。
    pub blocked: Option<WarpGateBlocked>,
    /// 当前接入电网档位。
    pub grid_tier: u8,
    /// 当前是否拿到满额供电。
    pub powered: bool,
    /// 当前勋章簿位掩码。
    pub medals_mask: u16,
}

/// 工业主线（跃迁门）权威通关事件载荷。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryVictory {
    /// 触发通关的跃迁门核心坐标（64 位 `Coord`）。
    pub pos: BlockPos,
    /// 首次激活的游戏毫秒时刻。
    pub at_ms: u64,
    /// 触发时刻已获得的勋章快照。
    pub medals: Vec<Medal>,
}
