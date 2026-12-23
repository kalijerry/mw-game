//! 服务端权威量化增量快照 [`ArmorDelta`] 与幂等应用（S07 / #3582 填充实现）。
use crate::state::{ArmorState, CellDamage};
use crate::types::{AnchorId, LocalCell, SeamId};

/// 单条接缝的量化增量状态记录。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamDeltaEntry {
    /// 接缝标识。
    pub seam_id: SeamId,
    /// 量化不可逆损伤值。
    pub damage_q: u16,
    /// 是否已完全断开。
    pub severed: bool,
    /// 可选的战地焊接效率覆盖值。
    pub efficiency_override: Option<f32>,
    /// 可选的战地补丁止裂锚点。
    pub patch_anchor: Option<AnchorId>,
}

/// 面向联机下发的服务端权威量化增量快照。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorDelta {
    /// 单调递增权威修订号（用于去重与乱序保护）。
    pub rev: u64,
    /// 是否为全量替换快照（用于后加入客户端初始同步）。
    pub is_full: bool,
    /// 变更的稀疏格损伤条目（按坐标字典序）。
    pub cells: Vec<(LocalCell, CellDamage)>,
    /// 变更的接缝状态条目（按 [`SeamId`] 升序）。
    pub seams: Vec<SeamDeltaEntry>,
}

/// 从脏标记集合构造增量快照（待 S07 实现）。
#[must_use]
pub fn build_delta(_state: &ArmorState) -> ArmorDelta {
    todo!("S07 (#3582) 实现增量快照提取")
}

/// 从完整稀疏侧车构造全量同步快照（待 S07 实现）。
#[must_use]
pub fn build_full_snapshot(_state: &ArmorState) -> ArmorDelta {
    todo!("S07 (#3582) 实现全量快照提取")
}

/// 将权威增量幂等应用到客户端镜像状态（待 S07 实现）。
pub fn apply_delta(_state: &mut ArmorState, _delta: &ArmorDelta) -> bool {
    todo!("S07 (#3582) 实现增量快照幂等应用")
}
