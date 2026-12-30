//! 重生锚充能状态机与磁石跨维绑定记录。

use crate::cinder_travel::{sq_u128, TravelDimension};
use crate::coords::BlockPos;

/// 重生锚最大充能格数。
pub const RESPAWN_ANCHOR_MAX_CHARGE: u8 = 4;
/// 非炽隙维度误用已充能重生锚时的爆炸威力。
pub const RESPAWN_ANCHOR_EXPLOSION_POWER: f32 = 5.0;

/// 使用萤石为重生锚充能的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorChargeOutcome {
    /// 充能成功并记录新电量（1..=[`RESPAWN_ANCHOR_MAX_CHARGE`]）。
    Charged {
        /// 充能后的格数。
        new_charge: u8,
    },
    /// 已满格，不再消耗萤石。
    AlreadyFull,
}

/// 玩家直接交互重生锚的结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnchorUseOutcome {
    /// 尚未充能，无法设定重生点。
    NeedsCharge,
    /// 在炽隙维度成功设定重生点。
    SpawnSet {
        /// 当前剩余充能格数。
        charge: u8,
    },
    /// 在非炽隙维度误用，锚点清空并触发爆炸。
    Explode {
        /// 爆炸威力。
        power: f32,
    },
}

/// 重生锚充能状态机（0..=[`RESPAWN_ANCHOR_MAX_CHARGE`] 格）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RespawnAnchorState {
    charge: u8,
}

impl RespawnAnchorState {
    /// 创建空电量的重生锚状态。
    pub const fn new() -> Self {
        Self { charge: 0 }
    }

    /// 以指定电量创建重生锚状态；超过上限时返回 `None`。
    pub const fn with_charge(charge: u8) -> Option<Self> {
        if charge <= RESPAWN_ANCHOR_MAX_CHARGE {
            Some(Self { charge })
        } else {
            None
        }
    }

    /// 返回当前充能格数。
    pub const fn charge(self) -> u8 {
        self.charge
    }

    /// 判断是否至少有 1 格充能。
    pub const fn is_charged(self) -> bool {
        self.charge > 0
    }

    /// 返回比较器模拟信号读数（0 / 3 / 7 / 11 / 15）。
    pub const fn comparator_signal(self) -> u8 {
        match self.charge {
            0 => 0,
            1 => 3,
            2 => 7,
            3 => 11,
            _ => 15,
        }
    }

    /// 尝试消耗 1 份萤石增加 1 格充能。
    pub fn add_glow_charge(&mut self) -> AnchorChargeOutcome {
        if self.charge >= RESPAWN_ANCHOR_MAX_CHARGE {
            return AnchorChargeOutcome::AlreadyFull;
        }
        self.charge += 1;
        AnchorChargeOutcome::Charged {
            new_charge: self.charge,
        }
    }

    /// 处理玩家对重生锚的空手/非萤石交互。
    pub fn interact(&mut self, dim: TravelDimension) -> AnchorUseOutcome {
        if self.charge == 0 {
            AnchorUseOutcome::NeedsCharge
        } else if dim == TravelDimension::CinderRift {
            AnchorUseOutcome::SpawnSet {
                charge: self.charge,
            }
        } else {
            self.charge = 0;
            AnchorUseOutcome::Explode {
                power: RESPAWN_ANCHOR_EXPLOSION_POWER,
            }
        }
    }

    /// 玩家重生时消耗 1 格充能，返回消耗后的剩余电量；无电量时返回 `None`。
    pub fn consume_on_respawn(&mut self) -> Option<u8> {
        if self.charge == 0 {
            return None;
        }
        self.charge -= 1;
        Some(self.charge)
    }
}

/// 磁石指南针绑定记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LodestoneBinding {
    /// 目标磁石所在维度。
    pub dimension: TravelDimension,
    /// 目标磁石世界方块坐标（64 位 [`Coord`](crate::coords::Coord)）。
    pub target: BlockPos,
}

/// 磁石指南针在特定观察位置的指向判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompassReading {
    /// 同维且目标存在，返回水平偏移与平方距离。
    Pointing {
        /// 目标相对观察者的 X 偏移。
        dx: i128,
        /// 目标相对观察者的 Z 偏移。
        dz: i128,
        /// 水平平方距离（饱和 `u128`）。
        distance_sq: u128,
    },
    /// 观察者与目标磁石不在同一维度，指针失锁乱转。
    DimensionMismatch,
    /// 目标磁石已被破坏或不存在，指针失锁。
    TargetLost,
}

impl LodestoneBinding {
    /// 创建一条新的磁石绑定记录。
    pub const fn new(dimension: TravelDimension, target: BlockPos) -> Self {
        Self { dimension, target }
    }

    /// 根据观察者所在维度、位置与目标磁石存在状态计算指南针读数。
    pub fn evaluate(
        self,
        viewer_dim: TravelDimension,
        viewer_pos: BlockPos,
        target_exists: bool,
    ) -> CompassReading {
        if !target_exists {
            return CompassReading::TargetLost;
        }
        if viewer_dim != self.dimension {
            return CompassReading::DimensionMismatch;
        }
        let dx = i128::from(self.target.x) - i128::from(viewer_pos.x);
        let dz = i128::from(self.target.z) - i128::from(viewer_pos.z);
        CompassReading::Pointing {
            dx,
            dz,
            distance_sq: sq_u128(dx).saturating_add(sq_u128(dz)),
        }
    }
}
