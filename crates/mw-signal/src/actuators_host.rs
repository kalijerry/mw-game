//! 信号执行器的宿主适配辅助：标准键名解析、64 位坐标朝向偏移与步进适配。
//!
//! 仅做无副作用的纯映射与状态推进转发，不访问世界存储或墙钟。

use crate::{Cell, DispenserState, ObserverState, FACES};

/// 信号执行器种类，对应底座登记的 5 类标准键名。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActuatorKind {
    /// 普通活塞。
    Piston,
    /// 粘性活塞。
    StickyPiston,
    /// 侦测器。
    Observer,
    /// 投掷器。
    Dispenser,
    /// 音符盒。
    NoteBlock,
}

impl ActuatorKind {
    /// 全部执行器种类，顺序固定。
    pub const ALL: [Self; 5] = [
        Self::Piston,
        Self::StickyPiston,
        Self::Observer,
        Self::Dispenser,
        Self::NoteBlock,
    ];

    /// 返回标准键名。
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Piston => "piston",
            Self::StickyPiston => "sticky_piston",
            Self::Observer => "observer",
            Self::Dispenser => "dispenser",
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

/// 驱动投掷器按轮询顺序挑选非空槽位，并同时返回其面向的目标 64 位坐标。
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MAX_LEVEL;
    use mw_coord::Coord;

    #[test]
    fn actuator_kind_key_roundtrip_and_suffixes() {
        for kind in ActuatorKind::ALL {
            let key = kind.as_key();
            assert_eq!(ActuatorKind::from_key(key), Some(kind));
            assert_eq!(ActuatorKind::from_block_name(key), Some(kind));
        }
        assert_eq!(
            ActuatorKind::from_block_name("piston:north"),
            Some(ActuatorKind::Piston)
        );
        assert_eq!(
            ActuatorKind::from_block_name("sticky_piston_on:up"),
            Some(ActuatorKind::StickyPiston)
        );
        assert_eq!(
            ActuatorKind::from_block_name("observer_on:east"),
            Some(ActuatorKind::Observer)
        );
        assert_eq!(
            ActuatorKind::from_block_name("dispenser_busy:west"),
            Some(ActuatorKind::Dispenser)
        );
        assert_eq!(
            ActuatorKind::from_block_name("note_block_on"),
            Some(ActuatorKind::NoteBlock)
        );
        assert_eq!(ActuatorKind::from_key("piston:north"), None);
        assert_eq!(ActuatorKind::from_key("unknown"), None);
        assert!(ActuatorKind::Piston.is_piston());
        assert!(!ActuatorKind::Piston.is_sticky_piston());
        assert!(ActuatorKind::StickyPiston.is_piston());
        assert!(ActuatorKind::StickyPiston.is_sticky_piston());
        assert!(!ActuatorKind::Observer.is_piston());
    }

    #[test]
    fn face_offset_supports_large_64bit_coords() {
        assert_eq!(face_index_from_name("east"), Some(0));
        assert_eq!(face_index_from_name("-x"), Some(1));
        assert_eq!(face_index_from_name("up"), Some(2));
        assert_eq!(face_index_from_name("down"), Some(3));
        assert_eq!(face_index_from_name("south"), Some(4));
        assert_eq!(face_index_from_name("north"), Some(5));
        assert_eq!(face_index_from_name("diagonal"), None);
        assert_eq!(face_offset(6), None);

        let large: Cell = [Coord::MAX, 0, Coord::MIN];
        assert_eq!(offset_cell(large, 0), Some([Coord::MIN, 0, Coord::MIN]));
        assert_eq!(offset_cell_checked(large, 0), None);
        assert_eq!(offset_cell_checked(large, 5), None);
        assert_eq!(
            offset_cell_checked(large, 2),
            Some([Coord::MAX, 1, Coord::MIN])
        );

        let far: Cell = [1_000_000_000_000, -5_000_000_000, 9_000_000_000_000];
        assert_eq!(
            offset_cell(far, 4),
            Some([1_000_000_000_000, -5_000_000_000, 9_000_000_000_001])
        );
        assert_eq!(offset_cell(far, 99), None);
    }

    #[test]
    fn step_observer_cell_detects_edge_and_invalid_face() {
        let origin: Cell = [10_000_000_000, 64, -20_000_000_000];
        let target: Cell = [10_000_000_001, 64, -20_000_000_000];
        let mut observer = ObserverState::new(0);

        assert_eq!(
            step_observer_cell(&mut observer, origin, 0, |c| {
                assert_eq!(c, target);
                None
            }),
            Some(0)
        );
        assert_eq!(
            step_observer_cell(&mut observer, origin, 0, |_| Some(42)),
            Some(MAX_LEVEL)
        );
        assert_eq!(
            step_observer_cell(&mut observer, origin, 0, |_| Some(42)),
            Some(0)
        );
        assert_eq!(
            step_observer_cell(&mut observer, origin, 6, |_| Some(99)),
            None
        );
    }

    #[test]
    fn step_dispenser_slot_polls_non_empty_with_target_cell() {
        let origin: Cell = [Coord::MAX - 1, 12, -3_000_000_000];
        let expected_target: Cell = [Coord::MAX, 12, -3_000_000_000];
        let mut dispenser = DispenserState::new();
        let slots = [0, 3, 0, 1];

        assert_eq!(
            step_dispenser_slot(&mut dispenser, origin, 0, &slots),
            Some((1, expected_target))
        );
        assert_eq!(
            step_dispenser_slot(&mut dispenser, origin, 0, &slots),
            Some((3, expected_target))
        );
        assert_eq!(
            step_dispenser_slot(&mut dispenser, origin, 0, &slots),
            Some((1, expected_target))
        );
        assert_eq!(
            step_dispenser_slot(&mut dispenser, origin, 0, &[0, 0, 0]),
            None
        );
        assert_eq!(step_dispenser_slot(&mut dispenser, origin, 7, &slots), None);
    }
}
