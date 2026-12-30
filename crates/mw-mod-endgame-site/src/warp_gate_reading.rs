//! 跃迁门对外的只读视图与通关事件。

use crate::warp_gate::WarpGateSite;
use mw_endgame::endgame_cls_reward::Medal;
use mw_endgame::warp_gate::commission::Commission;
use mw_endgame::warp_gate::rail::TRAVEL_MS;
use mw_endgame::warp_gate::ring::Ring;
use mw_endgame::warp_gate::voyage::Voyage;
use mw_endgame::warp_gate::{Aids, Side, WarpGateBlocked, WarpStep};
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

/// 一台沿工地轨道离开原位去支援其他方位的吊机或冷源车。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateToolMove {
    /// 所属跃迁门核心坐标（64 位 `Coord`）。
    pub core: BlockPos,
    /// `true` 为冷源车，`false` 为吊机。
    pub chiller: bool,
    /// 工装原来摆在哪个方位。
    pub home: Side,
    /// 正在支援哪个方位。
    pub side: Side,
    /// 这一趟轨道行程总毫秒数（`away * TRAVEL_MS`）。
    pub travel_ms: u64,
    /// 截至查询时刻已走过的行程毫秒数（钳制到 `0..=travel_ms`）。
    pub gone_ms: u64,
    /// 正在路上开动（已拿到电且尚未抵达目标方位）。
    pub moving: bool,
    /// 已抵达目标方位并正在通电作业（吊装或单独试）。
    pub working: bool,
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

impl WarpGateSite {
    /// 查询 `now_ms` 时刻所有沿工地轨道离开原位的吊机与冷源车；只读，不推进规则状态。
    pub fn tool_moves(&self, now_ms: u64) -> Vec<GateToolMove> {
        let st = self.client.shared.read().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        for (&core, row) in &st.rows {
            if row.state.is_activated() || row.state.ring().closed() {
                continue;
            }
            let starved = row.state.starved();
            let extra = now_ms.saturating_sub(row.last_ms);
            for side in Side::ALL {
                let Some(b) = row.state.ring().berths[side as usize] else {
                    continue;
                };
                let travel_ms = u64::from(b.away).saturating_mul(TRAVEL_MS);
                let Some(home) = b.tool.filter(|&h| h != side && travel_ms > 0) else {
                    continue;
                };
                let held = row.powered && starved & side.bit() == 0;
                let at_ms = if held {
                    b.at_ms.saturating_add(extra).min(b.duration())
                } else {
                    b.at_ms.min(b.duration())
                };
                out.push(GateToolMove {
                    core,
                    chiller: b.testing,
                    home,
                    side,
                    travel_ms,
                    gone_ms: at_ms.min(travel_ms),
                    moving: held && at_ms < travel_ms,
                    working: held && at_ms >= travel_ms,
                });
            }
        }
        out
    }
}
