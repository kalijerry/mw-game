//! 机柜分型：各型号给多少算力、顶几台排调度、挤到什么程度散不出热。数值都是暂定。

use crate::{CROWDED_SIDES, SCHED_WEIGHT, UNITS_PER_RACK, UNITS_PER_SCHED};

/// 加速型机柜给的算力份数（暂定）。
pub const UNITS_PER_ACCEL: u32 = 4;
/// 风冷机柜水平四面挨着几台机柜就吹不到风（暂定）。
pub const AIR_CROWDED_SIDES: usize = 2;

/// 除普通和光互连之外的机柜型号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// 调度型：算力减半，订单调度顶四台。
    Sched,
    /// 加速型：算力加倍，耗电和冷却水也加倍（在厂房工序里扣）。
    Accel,
    /// 风冷：不接水路，但两侧要空出风道。
    Air,
}

impl Model {
    /// 全部型号，顺序就是存档里的编号。
    pub const ALL: [Model; 3] = [Model::Sched, Model::Accel, Model::Air];

    /// 一台在跑时给的算力和顶几台排订单调度；`None` 是普通机柜。
    pub(crate) fn supply(model: Option<Model>) -> (u32, u32) {
        match model {
            Some(Model::Sched) => (UNITS_PER_SCHED, SCHED_WEIGHT),
            Some(Model::Accel) => (UNITS_PER_ACCEL, 1),
            Some(Model::Air) | None => (UNITS_PER_RACK, 1),
        }
    }

    /// 挨着这么多台机柜就过热。
    pub(crate) fn crowded(model: Option<Model>) -> usize {
        match model {
            Some(Model::Air) => AIR_CROWDED_SIDES,
            _ => CROWDED_SIDES,
        }
    }

    pub(crate) fn code(self) -> u8 {
        self as u8
    }

    pub(crate) fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }
}
