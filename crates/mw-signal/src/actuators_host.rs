//! 信号执行器的宿主适配辅助：标准键名解析、64 位坐标朝向偏移与步进适配。
//!
//! 仅做无副作用的纯映射与状态推进转发，不访问世界存储或墙钟。

use crate::{Cell, DispenserState, ObserverState, FACES};

/// 信号执行器种类，对应底座登记的 6 类标准键名。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActuatorKind {
    /// 普通活塞。
    Piston,
    /// 粘性活塞。
    StickyPiston,
    /// 侦测器。
    Observer,
    /// 发射器。
    Dispenser,
    /// 投掷器。
    Dropper,
    /// 音符盒。
    NoteBlock,
}

impl ActuatorKind {
    /// 全部执行器种类，顺序固定。
    pub const ALL: [Self; 6] = [
        Self::Piston,
        Self::StickyPiston,
        Self::Observer,
        Self::Dispenser,
        Self::Dropper,
        Self::NoteBlock,
    ];

    /// 返回标准键名。
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Piston => "piston",
            Self::StickyPiston => "sticky_piston",
            Self::Observer => "observer",
            Self::Dispenser => "dispenser",
            Self::Dropper => "dropper",
            Self::NoteBlock => "note_block",
        }
    }

    /// 按精确标准键名解析执行器种类。
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "piston" => Some(Self::Piston),
            "sticky_piston" => Some(Self::StickyPiston),
            "observer" => Some(Self::Observer),
            "dispenser" => Some(Self::Dispenser),
            "dropper" => Some(Self::Dropper),
            "note_block" => Some(Self::NoteBlock),
            _ => None,
        }
    }

    /// 按方块名（自动剥离 `:朝向` 与 `_on` / `_busy` 状态后缀）解析执行器种类。
    pub fn from_block_name(name: &str) -> Option<Self> {
        let base = name.split(':').next()?;
        let base = base
            .strip_suffix("_on")
            .or_else(|| base.strip_suffix("_busy"))
            .unwrap_or(base);
        Self::from_key(base)
    }

    /// 是否为活塞（含普通活塞与粘性活塞）。
    pub const fn is_piston(self) -> bool {
        matches!(self, Self::Piston | Self::StickyPiston)
    }

    /// 是否为粘性活塞。
    pub const fn is_sticky_piston(self) -> bool {
        matches!(self, Self::StickyPiston)
    }
}

/// 将朝向名称映射为 [`FACES`] 面索引（0..6）。
pub const fn face_index_from_name(name: &str) -> Option<usize> {
    match name.as_bytes() {
        b"east" | b"+x" => Some(0),
        b"west" | b"-x" => Some(1),
        b"up" | b"+y" => Some(2),
        b"down" | b"-y" => Some(3),
        b"south" | b"+z" => Some(4),
        b"north" | b"-z" => Some(5),
        _ => None,
    }
}

/// 将六向方块状态序（0 北/-z、1 东/+x、2 南/+z、3 西/-x、4 上/+y、5 下/-y）映射为 [`FACES`] 面索引。
pub const fn facing6_to_face(facing: u8) -> Option<usize> {
    match facing {
        0 => Some(5),
        1 => Some(0),
        2 => Some(4),
        3 => Some(1),
        4 => Some(2),
        5 => Some(3),
        _ => None,
    }
}

/// 返回 [`FACES`] 面索引对应的反面索引（0..6）；越界返回 `None`。
pub const fn opposite_face(face: usize) -> Option<usize> {
    if face < FACES.len() {
        Some(face ^ 1)
    } else {
        None
    }
}

/// 从带可选 `:朝向` 后缀的方块全名解析活塞 [`FACES`] 面索引（省略朝向后缀时为 `north`）。
pub fn piston_face_from_block_name(name: &str) -> Option<usize> {
    let stripped = name.strip_prefix("base:").unwrap_or(name);
    let suffix = stripped.split_once(':').map_or("north", |(_, dir)| dir);
    face_index_from_name(suffix)
}

/// 根据 [`FACES`] 面索引返回单格偏移向量；越界返回 `None`。
pub const fn face_offset(face: usize) -> Option<Cell> {
    if face < FACES.len() {
        Some(FACES[face])
    } else {
        None
    }
}

/// 按 [`FACES`] 面索引计算相邻 64 位坐标（溢出时回绕）；面索引越界返回 `None`。
pub fn offset_cell(origin: Cell, face: usize) -> Option<Cell> {
    let dir = face_offset(face)?;
    Some([
        origin[0].wrapping_add(dir[0]),
        origin[1].wrapping_add(dir[1]),
        origin[2].wrapping_add(dir[2]),
    ])
}

/// 按 [`FACES`] 面索引计算相邻 64 位坐标（溢出时返回 `None`）。
pub fn offset_cell_checked(origin: Cell, face: usize) -> Option<Cell> {
    let dir = face_offset(face)?;
    Some([
        origin[0].checked_add(dir[0])?,
        origin[1].checked_add(dir[1])?,
        origin[2].checked_add(dir[2])?,
    ])
}

/// 驱动侦测器采样其面向格方块编号并推进一步。
///
/// 面索引越界返回 `None`；目标格为空（`query_block` 返回 `None`）时按 `0` 号方块处理。
pub fn step_observer_cell(
    state: &mut ObserverState,
    origin: Cell,
    face: usize,
    query_block: impl Fn(Cell) -> Option<u32>,
) -> Option<u8> {
    let target = offset_cell(origin, face)?;
    let block_id = query_block(target).unwrap_or(0);
    Some(state.observe(block_id))
}

/// 驱动发射器按轮询顺序挑选非空槽位，并同时返回其面向的目标 64 位坐标。
///
/// 面索引越界、槽位为空切片或全部槽位数量为 0 时返回 `None`。
pub fn step_dispenser_slot(
    state: &mut DispenserState,
    origin: Cell,
    face: usize,
    slot_counts: &[u32],
) -> Option<(usize, Cell)> {
    let target = offset_cell(origin, face)?;
    let slot = state.select_next(slot_counts)?;
    Some((slot, target))
}

/// 驱动投掷器按轮询顺序挑选非空槽位，并同时返回其面向的目标 64 位坐标。
///
/// 面索引越界、槽位为空切片或全部槽位数量为 0 时返回 `None`。
pub fn step_dropper_slot(
    state: &mut DispenserState,
    origin: Cell,
    face: usize,
    slot_counts: &[u32],
) -> Option<(usize, Cell)> {
    step_dispenser_slot(state, origin, face, slot_counts)
}

#[cfg(test)]
mod tests;
