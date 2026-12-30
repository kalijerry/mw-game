//! 终境虚空圣所生命周期与外岛折跃门解锁/传送状态机。
//!
//! 本模块复用 [`crate::void_sanctum`] 的重召校验、首次通关幂等账本与外岛坐标映射，
//! 串联“界核守卫活跃态 → 击杀结算与折跃门解锁 → 晶柱重召 → 外岛折跃门双向传送”
//! 的完整确定性流程。不依赖墙钟时间、线程、文件系统或 `unsafe`，所有世界坐标使用
//! 64 位 [`Coord`]。

use crate::coords::{BlockPos, Coord};
use crate::void_sanctum::{
    outer_gate_ring_pos, outer_island_target_pos, validate_resummon_pillars, DefeatRecord,
    ResummonError, SanctumClearLedger, SANCTUM_MAX_OUTER_GATES, SANCTUM_OUTER_GATE_RING_RADIUS,
    SANCTUM_OUTER_TARGET_DEFAULT_RADIUS, SANCTUM_OUTER_TARGET_DEFAULT_Y,
};

/// 虚空圣所的空间布局参数（主岛归途星门中心、外岛折跃门环周半径与目标半径）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SanctumLayout {
    /// 主岛归途星门基准格坐标。
    pub gate_center: BlockPos,
    /// 主岛环周外岛折跃门半径（格）。
    pub gate_ring_radius: Coord,
    /// 远端外岛传送目标水平半径（格）。
    pub outer_target_radius: Coord,
    /// 远端外岛传送目标高度（格）。
    pub outer_target_y: Coord,
}

impl SanctumLayout {
    /// 使用模块默认半径与高度在指定归途星门中心构造布局。
    pub const fn default_at(gate_center: BlockPos) -> Self {
        Self {
            gate_center,
            gate_ring_radius: SANCTUM_OUTER_GATE_RING_RADIUS,
            outer_target_radius: SANCTUM_OUTER_TARGET_DEFAULT_RADIUS,
            outer_target_y: SANCTUM_OUTER_TARGET_DEFAULT_Y,
        }
    }
}

/// 外岛折跃门传送方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GateDirection {
    /// 从主岛环周折跃门前往远端浮空外岛。
    ToOuterIsland,
    /// 从远端浮空外岛折跃门返回主岛环周。
    ToMainIsland,
}

/// 一次已校验通过的外岛折跃门双向传送结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GateTransfer {
    /// 折跃门槽位（`0..SANCTUM_MAX_OUTER_GATES`）。
    pub slot: usize,
    /// 传送方向。
    pub direction: GateDirection,
    /// 起点格坐标。
    pub source: BlockPos,
    /// 终点格坐标。
    pub destination: BlockPos,
}

/// 外岛折跃门查询或传送失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GateError {
    /// 折跃门槽位超出 `[0, SANCTUM_MAX_OUTER_GATES)` 范围。
    SlotOutOfRange {
        /// 请求的槽位。
        slot: usize,
        /// 允许的槽位上限（不含）。
        max: usize,
    },
    /// 折跃门尚未解锁。
    GateLocked {
        /// 请求的槽位。
        slot: usize,
        /// 当前已解锁数量。
        unlocked: usize,
    },
    /// 当前布局参数无法生成有效折跃门坐标（例如半径非正或小于外岛最小半径）。
    InvalidGeometry,
}

/// 圣所生命周期状态机操作失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SanctumFlowError {
    /// 尝试结算击败时，首领当前并不处于活跃态。
    WardenNotActive,
    /// 重召晶柱校验未通过。
    Resummon(ResummonError),
    /// 外岛折跃门查询或传送被拒绝。
    Gate(GateError),
}

impl From<ResummonError> for SanctumFlowError {
    fn from(err: ResummonError) -> Self {
        Self::Resummon(err)
    }
}

impl From<GateError> for SanctumFlowError {
    fn from(err: GateError) -> Self {
        Self::Gate(err)
    }
}

/// 终境虚空圣所生命周期与外岛折跃门状态机。
///
/// 初始状态默认首领活跃（场次编号为 `1`）；首次击败会记录幂等首通并解锁 0 号外岛折跃门，
/// 后续每次合法重召与击败依次解锁下一个槽位，上限为 [`SANCTUM_MAX_OUTER_GATES`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SanctumFlow {
    layout: SanctumLayout,
    ledger: SanctumClearLedger,
    warden_active: bool,
    active_run_id: Option<u64>,
    next_run_id: u64,
}

impl SanctumFlow {
    /// 在指定归途星门中心创建默认布局的状态机，首领初始处于活跃态（场次 `1`）。
    pub const fn new(gate_center: BlockPos) -> Self {
        Self::with_layout(SanctumLayout::default_at(gate_center), true)
    }

    /// 按自定义布局和初始首领活跃态创建状态机。
    pub const fn with_layout(layout: SanctumLayout, warden_active: bool) -> Self {
        let (active_run_id, next_run_id) = if warden_active {
            (Some(1), 2)
        } else {
            (None, 1)
        };
        Self {
            layout,
            ledger: SanctumClearLedger::new(),
            warden_active,
            active_run_id,
            next_run_id,
        }
    }

    /// 返回当前圣所布局参数。
    pub const fn layout(&self) -> SanctumLayout {
        self.layout
    }

    /// 返回首领通关与折跃门解锁账本的只读视图。
    pub const fn ledger(&self) -> &SanctumClearLedger {
        &self.ledger
    }

    /// 当前首领是否处于活跃战斗态。
    pub const fn is_warden_active(&self) -> bool {
        self.warden_active
    }

    /// 若首领处于活跃态，返回当前场次编号。
    pub const fn active_run_id(&self) -> Option<u64> {
        self.active_run_id
    }

    /// 当前已解锁的外岛折跃门总数（`0..=SANCTUM_MAX_OUTER_GATES`）。
    pub const fn unlocked_gates(&self) -> usize {
        self.ledger.unlocked_gates()
    }

    /// 判断指定槽位的外岛折跃门是否已解锁。
    pub const fn is_gate_unlocked(&self, slot: usize) -> bool {
        slot < SANCTUM_MAX_OUTER_GATES && slot < self.ledger.unlocked_gates()
    }

    /// 结算一次首领击败事件。
    ///
    /// - 若首领不在活跃态，返回 [`SanctumFlowError::WardenNotActive`]，状态不变。
    /// - 若首领在活跃态，切换为非活跃态，将本次 `run_id` 记入 [`SanctumClearLedger`]，
    ///   保证首通幂等并按上限解锁下一座外岛折跃门。
    pub fn record_warden_defeat(&mut self) -> Result<DefeatRecord, SanctumFlowError> {
        if !self.warden_active {
            return Err(SanctumFlowError::WardenNotActive);
        }
        let run_id = self.active_run_id.unwrap_or(0);
        self.warden_active = false;
        self.active_run_id = None;
        Ok(self.ledger.record_defeat(run_id))
    }

    /// 校验归途星门四侧重召晶柱并尝试重新激活首领。
    ///
    /// 成功时分配新的单调递增场次编号并返回该编号；失败时状态保持不变。
    pub fn try_resummon(&mut self, placed_pillars: &[BlockPos]) -> Result<u64, ResummonError> {
        validate_resummon_pillars(self.layout.gate_center, placed_pillars, self.warden_active)?;
        let run_id = self.next_run_id;
        self.next_run_id = self.next_run_id.saturating_add(1);
        self.warden_active = true;
        self.active_run_id = Some(run_id);
        Ok(run_id)
    }

    /// 查询第 `slot` 座外岛折跃门在主岛环周与远端外岛之间的双向传送端点。
    ///
    /// 槽位越界、尚未解锁或布局半径非法时返回对应 [`GateError`]。
    pub fn query_gate_transfer(
        &self,
        slot: usize,
        direction: GateDirection,
    ) -> Result<GateTransfer, GateError> {
        if slot >= SANCTUM_MAX_OUTER_GATES {
            return Err(GateError::SlotOutOfRange {
                slot,
                max: SANCTUM_MAX_OUTER_GATES,
            });
        }
        let unlocked = self.ledger.unlocked_gates();
        if slot >= unlocked {
            return Err(GateError::GateLocked { slot, unlocked });
        }
        let main_pos =
            outer_gate_ring_pos(slot, self.layout.gate_center, self.layout.gate_ring_radius)
                .ok_or(GateError::InvalidGeometry)?;
        let outer_pos = outer_island_target_pos(
            slot,
            self.layout.outer_target_radius,
            self.layout.outer_target_y,
        )
        .ok_or(GateError::InvalidGeometry)?;

        let (source, destination) = match direction {
            GateDirection::ToOuterIsland => (main_pos, outer_pos),
            GateDirection::ToMainIsland => (outer_pos, main_pos),
        };
        Ok(GateTransfer {
            slot,
            direction,
            source,
            destination,
        })
    }

    /// 返回第 `slot` 座已解锁折跃门的 `(主岛端点, 外岛端点)` 配对。
    pub fn gate_endpoints(&self, slot: usize) -> Result<(BlockPos, BlockPos), GateError> {
        let transfer = self.query_gate_transfer(slot, GateDirection::ToOuterIsland)?;
        Ok((transfer.source, transfer.destination))
    }
}
