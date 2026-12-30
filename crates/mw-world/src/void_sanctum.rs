//! 终境虚空圣所的首领重召校验、首次通关幂等账本与外岛折跃门坐标映射。
//!
//! 本模块为纯底座规则，不依赖图形、线程或墙钟时间；所有世界格坐标统一使用 64 位 [`Coord`]，
//! 外岛半径与距离比较使用 `i128` 防止负坐标与极端坐标溢出。

use crate::coords::{BlockPos, Coord, HORIZONTAL_LIMIT};

/// 重新召唤界核守卫所需的圣所晶柱数量。
pub const SANCTUM_RESUMMON_PILLAR_COUNT: usize = 4;
/// 主岛环周可解锁的外岛折跃门上限。
pub const SANCTUM_MAX_OUTER_GATES: usize = 20;
/// 终境浮空外岛群距离原点的最小水平半径（格）。
pub const SANCTUM_OUTER_ISLAND_MIN_RADIUS: Coord = 1000;
/// 主岛外岛折跃门默认环周半径（格）。
pub const SANCTUM_OUTER_GATE_RING_RADIUS: Coord = 96;
/// 外岛折跃门默认传送目标水平半径（格）。
pub const SANCTUM_OUTER_TARGET_DEFAULT_RADIUS: Coord = 1024;
/// 外岛折跃门默认传送目标高度（格）。
pub const SANCTUM_OUTER_TARGET_DEFAULT_Y: Coord = 64;
/// 归途星门四侧摆放重召晶柱的标准水平偏置（格）。
pub const SANCTUM_RESUMMON_OFFSET: Coord = 3;

/// 重召晶柱校验失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResummonError {
    /// 首领当前仍在场，不能重复召唤。
    AlreadyActive,
    /// 晶柱数量不等于 [`SANCTUM_RESUMMON_PILLAR_COUNT`]。
    WrongPillarCount {
        /// 要求的数量。
        expected: usize,
        /// 实际提供的数量。
        got: usize,
    },
    /// 存在重复坐标的晶柱。
    DuplicatePillar(BlockPos),
    /// 晶柱高度与归途星门基准面不一致。
    WrongHeight {
        /// 基准高度。
        expected: Coord,
        /// 实际高度。
        got: Coord,
    },
    /// 晶柱不在标准四侧环周槽位上。
    MisalignedPillar(BlockPos),
}

/// 单次击败首领后的账本更新结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DefeatRecord {
    /// 是否为首次通关。
    pub is_first_clear: bool,
    /// 本次新解锁的外岛折跃门槽位（`0..SANCTUM_MAX_OUTER_GATES`）；已全部解锁时为 `None`。
    pub unlocked_gate_index: Option<usize>,
    /// 累计击败次数。
    pub total_clears: u64,
    /// 当前已解锁的外岛折跃门总数。
    pub unlocked_gates: usize,
}

/// 虚空圣所首次通关里程碑与折跃门解锁账本。
///
/// 首次通关标记具有严格幂等性：首次记录后，后续重召击败不会覆盖 `first_clear_run_id`，
/// 也不会再次将 `is_first_clear` 置为 `true`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SanctumClearLedger {
    first_clear_done: bool,
    first_clear_run_id: Option<u64>,
    total_clears: u64,
    unlocked_gates: u8,
}

impl SanctumClearLedger {
    /// 创建尚未通关的空账本。
    pub const fn new() -> Self {
        Self {
            first_clear_done: false,
            first_clear_run_id: None,
            total_clears: 0,
            unlocked_gates: 0,
        }
    }

    /// 是否已完成首次通关。
    pub const fn first_clear_done(&self) -> bool {
        self.first_clear_done
    }

    /// 首次通关对应的场次编号。
    pub const fn first_clear_run_id(&self) -> Option<u64> {
        self.first_clear_run_id
    }

    /// 累计击败首领次数。
    pub const fn total_clears(&self) -> u64 {
        self.total_clears
    }

    /// 当前已解锁的外岛折跃门数量（上限 [`SANCTUM_MAX_OUTER_GATES`]）。
    pub const fn unlocked_gates(&self) -> usize {
        self.unlocked_gates as usize
    }

    /// 记录一次首领击败事件，保证首次通关幂等并依次解锁至多 20 座外岛折跃门。
    pub fn record_defeat(&mut self, run_id: u64) -> DefeatRecord {
        let is_first_clear = !self.first_clear_done;
        if is_first_clear {
            self.first_clear_done = true;
            self.first_clear_run_id = Some(run_id);
        }
        self.total_clears = self.total_clears.saturating_add(1);

        let unlocked_gate_index = if (self.unlocked_gates as usize) < SANCTUM_MAX_OUTER_GATES {
            let idx = self.unlocked_gates as usize;
            self.unlocked_gates += 1;
            Some(idx)
        } else {
            None
        };

        DefeatRecord {
            is_first_clear,
            unlocked_gate_index,
            total_clears: self.total_clears,
            unlocked_gates: self.unlocked_gates as usize,
        }
    }
}

/// 返回归途星门四侧环周摆放重召晶柱的 4 个标准格坐标。
pub fn resummon_pillar_positions(
    gate_center: BlockPos,
) -> [BlockPos; SANCTUM_RESUMMON_PILLAR_COUNT] {
    let off = SANCTUM_RESUMMON_OFFSET;
    [
        BlockPos::new(
            gate_center
                .x
                .saturating_add(off)
                .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
            gate_center.y,
            gate_center.z,
        ),
        BlockPos::new(
            gate_center
                .x
                .saturating_sub(off)
                .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
            gate_center.y,
            gate_center.z,
        ),
        BlockPos::new(
            gate_center.x,
            gate_center.y,
            gate_center
                .z
                .saturating_add(off)
                .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
        ),
        BlockPos::new(
            gate_center.x,
            gate_center.y,
            gate_center
                .z
                .saturating_sub(off)
                .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
        ),
    ]
}

/// 校验玩家在归途星门周围摆放的 4 枚晶柱是否满足重召条件。
pub fn validate_resummon_pillars(
    gate_center: BlockPos,
    placed: &[BlockPos],
    warden_active: bool,
) -> Result<(), ResummonError> {
    if warden_active {
        return Err(ResummonError::AlreadyActive);
    }
    if placed.len() != SANCTUM_RESUMMON_PILLAR_COUNT {
        return Err(ResummonError::WrongPillarCount {
            expected: SANCTUM_RESUMMON_PILLAR_COUNT,
            got: placed.len(),
        });
    }

    let expected = resummon_pillar_positions(gate_center);
    for (i, &pos) in placed.iter().enumerate() {
        if placed[..i].contains(&pos) {
            return Err(ResummonError::DuplicatePillar(pos));
        }
        if pos.y != gate_center.y {
            return Err(ResummonError::WrongHeight {
                expected: gate_center.y,
                got: pos.y,
            });
        }
        if !expected.contains(&pos) {
            return Err(ResummonError::MisalignedPillar(pos));
        }
    }
    Ok(())
}

/// 按累计击败次数计算已解锁的外岛折跃门数量。
pub const fn unlocked_outer_gate_count(defeats: u64) -> usize {
    if defeats >= SANCTUM_MAX_OUTER_GATES as u64 {
        SANCTUM_MAX_OUTER_GATES
    } else {
        defeats as usize
    }
}

/// 返回第 `slot` 座外岛折跃门的确定性环周方位角（弧度）。
///
/// 槽位超出 `0..SANCTUM_MAX_OUTER_GATES` 时返回 `None`。
pub fn outer_gate_angle_rad(slot: usize) -> Option<f64> {
    if slot >= SANCTUM_MAX_OUTER_GATES {
        return None;
    }
    Some((slot as f64) * std::f64::consts::TAU / (SANCTUM_MAX_OUTER_GATES as f64))
}

/// 将环周偏移按 `origin` 与 [`HORIZONTAL_LIMIT`] 安全钳制为 64 位 [`BlockPos`]。
fn ring_point(origin: BlockPos, radius: Coord, angle: f64, y: Coord) -> BlockPos {
    let r = radius as f64;
    let dx = (r * angle.cos()).round() as Coord;
    let dz = (r * angle.sin()).round() as Coord;
    let x = origin
        .x
        .saturating_add(dx)
        .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT);
    let z = origin
        .z
        .saturating_add(dz)
        .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT);
    BlockPos::new(x, y, z)
}

/// 计算第 `slot` 座外岛折跃门在主岛环周的 64 位格坐标。
///
/// 槽位越界或半径非正时返回 `None`。
pub fn outer_gate_ring_pos(slot: usize, origin: BlockPos, ring_radius: Coord) -> Option<BlockPos> {
    if ring_radius <= 0 {
        return None;
    }
    let angle = outer_gate_angle_rad(slot)?;
    Some(ring_point(origin, ring_radius, angle, origin.y))
}

/// 将第 `slot` 座外岛折跃门映射至远端终境浮空外岛的 64 位传送目标坐标。
///
/// 要求 `slot < SANCTUM_MAX_OUTER_GATES` 且 `target_radius >= SANCTUM_OUTER_ISLAND_MIN_RADIUS`。
pub fn outer_island_target_pos(
    slot: usize,
    target_radius: Coord,
    target_y: Coord,
) -> Option<BlockPos> {
    if target_radius < SANCTUM_OUTER_ISLAND_MIN_RADIUS {
        return None;
    }
    let angle = outer_gate_angle_rad(slot)?;
    Some(ring_point(
        BlockPos::new(0, target_y, 0),
        target_radius,
        angle,
        target_y,
    ))
}

/// 判断水平坐标 `(x, z)` 是否位于距原点至少 [`SANCTUM_OUTER_ISLAND_MIN_RADIUS`] 格的外岛带。
///
/// 使用 `i128` 分量比较与饱和平方和，避免极端 64 位坐标溢出。
pub const fn is_in_outer_island_zone(x: Coord, z: Coord) -> bool {
    let min_r = SANCTUM_OUTER_ISLAND_MIN_RADIUS as i128;
    let dx = (x as i128).abs();
    let dz = (z as i128).abs();
    if dx >= min_r || dz >= min_r {
        return true;
    }
    let dist_sq = dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz));
    dist_sq >= min_r * min_r
}

/// 判断三维格坐标的水平投影是否位于终境浮空外岛带内。
pub const fn is_pos_in_outer_island_zone(pos: BlockPos) -> bool {
    is_in_outer_island_zone(pos.x, pos.z)
}
