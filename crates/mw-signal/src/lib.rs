//! 信号电路的模拟核心：整网信号线、逻辑元件、信号源与受控端。
//!
//! 只认坐标和 [`Part`]，不认识方块、世界、墙钟和宿主。用法固定为四步：
//! [`Circuit::place`] 摆件或拆件，[`Circuit::set_source`] 改信号源强度，[`Circuit::step`] 推进一步，
//! 再从返回的 [`Change`] 清单得知哪些受控端的输入变了。
//!
//! 规则：
//! - 面贴面、同色的信号线是一张网，强度处处相同，取所有驱动它的强度的最大值，不随距离衰减。
//! - 每个元件至少延时一步，所以同一步内的求值先后不影响结果，环路也总有定义。
//! - 一步里每张网、每个元件最多算一次；没有变化的部分不算。大半元件都在动时改为顺序全算，结果相同。
//!
//! 强度为 0 至 [`MAX_LEVEL`]。一步对应多少游戏时间由宿主决定。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod activity;
mod actuators;
mod actuators_host;
mod cells;
mod chip;
mod meter;
mod part;
mod port;
mod save;
mod split;
mod step;
mod sweep;
mod topology;
mod vibration;

pub use activity::Activity;
pub use actuators::{
    plan_piston_push, plan_sticky_piston_push, DispenserState, NotePitch, ObserverState,
    PistonAction, PistonMove, PistonPlan, PistonReject, StickyKind, OBSERVER_PULSE_TICKS,
    PISTON_PUSH_LIMIT,
};
pub use actuators_host::{
    face_index_from_name, face_offset, facing6_to_face, offset_cell, offset_cell_checked,
    opposite_face, piston_face_from_block_name, step_dispenser_slot, step_dropper_slot,
    step_observer_cell, ActuatorKind,
};
pub use cells::FACES;
pub use chip::{Chip, Design};
use mw_coord::Coord;
pub use part::{Dir, Op, Part, MAX_DELAY};
pub use port::PortChange;
pub use vibration::{
    line_blocked_by_wool, sensor_accepts, within_vibration_radius, VibrationEvent, VibrationKind,
    MAX_RESONANCE_HOPS, MAX_VIBRATION_EVENTS_PER_STEP, VIBRATION_RADIUS,
};

use cells::Cells;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
mod place;

/// 按格子存的表。只按键查，遍历顺序不影响结果。
pub(crate) type CellMap<T> = HashMap<Cell, T, BuildHasherDefault<cells::Mix>>;

/// 格子坐标。
pub type Cell = [Coord; 3];

/// 最大信号强度。
pub const MAX_LEVEL: u8 = 15;

/// 一格还没生效的摆放。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Edit {
    pub part: Option<Part>,
    /// 中间拆掉过，状态从头开始。
    pub anew: bool,
}

/// 一个受控端的输入强度变化。`old` 为 0 且 `new` 大于 0 就是上升沿。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    /// 受控端所在格。
    pub cell: Cell,
    /// 上一步的强度。
    pub old: u8,
    /// 这一步的强度。
    pub new: u8,
}

/// 读数，给界面、性能统计和测试用。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// 现有的网数。
    pub nets: usize,
    /// 元件与信号源总数。
    pub drivers: usize,
    /// 受控端数。
    pub sinks: usize,
    /// 最近一步求值的元件数。
    pub evaluated: usize,
    /// 最近一步是否走了顺序全算。
    pub sweeping: bool,
}

/// 输入从哪里来：一张网，或直接贴着的一个驱动件。编码为 `编号 * 2 + 是否驱动件`，
/// 直接当作 [`Circuit::value`] 的下标。0 号网不给任何线用，强度恒为 0，表示“没有”。
pub(crate) const NONE: u32 = 0;

pub(crate) const fn net_ref(id: u32) -> u32 {
    id << 1
}

pub(crate) const fn driver_ref(id: u32) -> u32 {
    (id << 1) | 1
}

/// 一张网。成员格只记数量，要逐格处理时沿线搜索。
#[derive(Clone, Debug, Default)]
pub(crate) struct Net {
    pub color: u8,
    pub cells: u32,
    /// 每种强度各有几个驱动。
    pub count: [u32; MAX_LEVEL as usize + 1],
    pub readers: Readers,
}

/// 读者名单：驱动件编号乘二，受控端编号乘二加一。允许过期和重复，用时核对，攒多了再清。
#[derive(Clone, Debug, Default)]
pub(crate) struct Readers {
    pub list: Vec<u32>,
    pub live: u32,
}

/// 元件与信号源，按列存放。
#[derive(Clone, Debug, Default)]
pub(crate) struct Drivers {
    pub cell: Vec<Cell>,
    /// 槽位每次改用加一，使在途的旧变化失效。
    pub gen: Vec<u32>,
    pub part: Vec<Part>,
    pub op: Vec<Op>,
    pub delay: Vec<u8>,
    /// 最近一次算出、可能还在延时里的输出。
    pub goal: Vec<u8>,
    /// 全算时的延时队列：每四位是一步后的输出，低位在前。
    pub pipe: Vec<u32>,
    /// 后、左、右三个输入。
    pub input: Vec<[u32; 3]>,
    /// 正驱动着的网，元件只用第一项。
    pub feeds: Vec<[u32; 6]>,
    pub readers: Vec<Readers>,
    pub marked: Vec<bool>,
    /// 上次取走活动记录以来输出变过几次，封顶。
    pub flips: Vec<u8>,
    /// 上次取活动记录时算不算频繁。
    pub busy: Vec<bool>,
    /// 侧面可作为延时锁定源的输入掩码：第 0 位左侧，第 1 位右侧。
    pub side_lock_mask: Vec<u8>,
    /// 延时元件上一拍结束时是否被侧面强信号锁定。
    pub locked: Vec<bool>,
    /// 比较/相减元件从背面（或隔一实心块）读到的外部 0–15 模拟强度。
    pub back_analog: Vec<u8>,
    pub free: Vec<u32>,
}

/// 受控端，按列存放。
#[derive(Clone, Debug, Default)]
pub(crate) struct Sinks {
    pub cell: Vec<Cell>,
    pub level: Vec<u8>,
    pub input: Vec<[u32; 6]>,
    pub used: Vec<bool>,
    /// 只看这一面的端口输入，[`port::WHOLE`] 是普通受控端。
    pub face: Vec<u8>,
    pub marked: Vec<bool>,
    pub flips: Vec<u8>,
    /// 上次取活动记录时算不算频繁。
    pub busy: Vec<bool>,
    pub free: Vec<u32>,
}

/// 延时中的一次输出变化。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pending {
    pub driver: u32,
    pub gen: u32,
    pub level: u8,
}

/// 一个维度里的全部信号电路。
#[derive(Clone, Debug, Default)]
pub struct Circuit {
    pub(crate) cells: Cells,
    pub(crate) nets: Vec<Net>,
    /// 网与驱动件的现有强度，按 [`net_ref`] 与 [`driver_ref`] 交错存放。
    pub(crate) value: Vec<u8>,
    pub(crate) net_marked: Vec<bool>,
    pub(crate) net_free: Vec<u32>,
    pub(crate) retired: Vec<u32>,
    pub(crate) touched: Vec<u32>,
    pub(crate) drivers: Drivers,
    pub(crate) sinks: Sinks,
    pub(crate) ports: port::Ports,
    pub(crate) port_changes: Vec<PortChange>,
    pub(crate) dirty: Vec<u32>,
    pub(crate) dirty_sinks: Vec<u32>,
    /// 受控端按坐标的先后，全算时照它走一遍就不必排序。摆放受控端后清空，用时重建。
    pub(crate) sink_order: Vec<u32>,
    pub(crate) wheel: Vec<Vec<Pending>>,
    pub(crate) now: u64,
    pub(crate) edits: CellMap<Edit>,
    pub(crate) changes: Vec<Change>,
    /// 有活动记录的件：驱动件编号乘二，受控端编号乘二加一。
    pub(crate) flipped: Vec<u32>,
    /// 上次取活动记录时算频繁的件，编码同上。
    pub(crate) busy: Vec<u32>,
    pub(crate) sweeping: bool,
    pub(crate) busy_steps: u8,
    pub(crate) evaluated: usize,
    /// 容器与雕像提供给比较器/相减器背面的只读强度，不驱动导线或受控端。
    pub(crate) meters: CellMap<u8>,
}

impl Circuit {
    /// 空电路，步数从 0 起。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已推进的步数。
    pub fn steps(&self) -> u64 {
        self.now
    }

    /// 没有任何件，也没有待处理的摆放。
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.edits.values().all(|e| e.part.is_none())
    }
}
