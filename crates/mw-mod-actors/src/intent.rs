//! 意图：操作加可选的预期修订。

use mw_runtime::{ActorPose, ChunkPos, Residency};

/// 生物域的操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// 在位置生成一个静止的活跃实体，编号取域内单调计数。
    Spawn {
        /// 种类的稳定名称，须在本域登记。
        kind: String,
        /// 位置（毫米）。
        pos_mm: [i32; 3],
        /// 覆盖种类规格里的驻留方式，`None` 沿用规格。
        residency: Option<Residency>,
    },
    /// 直接设置活跃实体的位姿并同步区块索引；位姿不变不产生事件。
    SetPose {
        /// 实体编号。
        id: u64,
        /// 新位姿。
        pose: ActorPose,
    },
    /// 设置活跃实体下一次被动转向的时刻（`u64::MAX` 暂停被动游走）。
    SetNextTurn {
        /// 实体编号。
        id: u64,
        /// 时刻（游戏毫秒）。
        next_turn_ms: u64,
    },
    /// 只整数推进被动游走到 `until_ms`，不做区块停放与唤醒（区块进出由宿主另用
    /// [`Op::Park`]、[`Op::Unpark`] 通知）。切段推进与一次推进结果相同。
    Step {
        /// 目标游戏毫秒，不得早于当前时刻。
        until_ms: u64,
    },
    /// 移除活跃实体。
    Despawn {
        /// 实体编号。
        id: u64,
    },
    /// 推进到游戏时刻 `until_ms`。已加载区块之外的活跃实体先停放（临时实体销毁），
    /// 已加载区块内的停放实体先唤醒，再整数推进，所以任意切分结果一致。
    Advance {
        /// 目标游戏毫秒，不得早于当前时刻。
        until_ms: u64,
        /// 已加载的区块。
        loaded_regions: Vec<ChunkPos>,
    },
    /// 停放区块内的实体，不改时钟。
    Park {
        /// 区块。
        region: ChunkPos,
    },
    /// 唤醒区块停放桶内的实体，不改时钟。
    Unpark {
        /// 区块。
        region: ChunkPos,
    },
}

/// 一次意图。`expect_rev` 为发起方读到的修订：`Despawn` 比对该实体，其余比对整个域。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    /// 操作。
    pub op: Op,
    /// 预期修订，`None` 不核对。
    pub expect_rev: Option<u64>,
}

impl Intent {
    /// 不带预期修订的意图。
    pub fn new(op: Op) -> Self {
        Self {
            op,
            expect_rev: None,
        }
    }
}
