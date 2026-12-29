//! 气泡柱与强效硫块间歇泉升降机的纯底座规则。
//!
//! 本模块只依赖世界只读接口 [`BlockAccess`]、方块注册表 [`BlockRegistry`] 与整数游戏毫秒，
//! 不读取墙钟、不起线程。所有位置运算使用 64 位 [`Coord`] 与检查加法，避免极端坐标溢出。
//! - **气泡柱**：水源柱底部紧邻魂土系方块生成上升气泡柱，紧邻岩浆块生成下沉漩涡柱；
//!   两者均可补氧，漩涡柱在实体未潜行时造成灼伤。
//! - **强效硫块间歇泉**：水下强效硫块下方为熔岩时持续喷发、下方为岩浆块时按游戏毫秒周期喷发、
//!   无热源时休眠并散发毒气。喷发时按上方 1..=4 格连续水深将推升高度映射至最高 20 格。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, Coord};
use crate::fire::is_soul_base;
use crate::fluid_def::FluidClass;
use crate::world::BlockAccess;

/// 岩浆块方块名。
pub const MAGMA_BLOCK: &str = "base:magma";
/// 强效硫块方块名（9 硫块合成）。
pub const DENSE_SULFUR_BLOCK: &str = "base:dense_sulfur";

/// 气泡柱最大向上扫描深度（格），防止极端水柱遍历失控。
pub const MAX_BUBBLE_COLUMN_HEIGHT: usize = 64;
/// 上升气泡柱目标竖直速度（格/秒）。
pub const BUBBLE_UP_SPEED: f32 = 10.0;
/// 下沉漩涡柱目标竖直速度（格/秒）。
pub const BUBBLE_DOWN_SPEED: f32 = -5.0;
/// 气泡柱竖直速度逼近加速度（格/秒²）。
pub const BUBBLE_VERTICAL_ACCEL: f32 = 30.0;
/// 岩浆块/下沉漩涡柱单次非潜行灼伤伤害。
pub const MAGMA_BURN_DAMAGE: u32 = 1;

/// 间歇泉周期喷发总周期（游戏毫秒）。
pub const GEYSER_PERIOD_MS: u64 = 4_000;
/// 间歇泉单周期内喷发持续时长（游戏毫秒）。
pub const GEYSER_ERUPT_DURATION_MS: u64 = 1_500;
/// 间歇泉有效水深上限（格）。
pub const GEYSER_MAX_WATER_DEPTH: u8 = 4;
/// 间歇泉最大推升高度（格）。
pub const GEYSER_MAX_LIFT_HEIGHT: u8 = 20;

/// 气泡柱类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BubbleKind {
    /// 上升气泡柱（魂土系驱动）。
    Up,
    /// 下沉漩涡柱（岩浆块驱动）。
    Down,
}

/// 气泡柱作用于实体的接触效果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleContact {
    /// 气泡柱方向类型。
    pub kind: BubbleKind,
    /// 是否为水中实体补充氧气。
    pub restores_oxygen: bool,
    /// 本次接触是否触发灼伤伤害（0 表示无伤）。
    pub burn_damage: u32,
    /// 目标竖直速度（格/秒）。
    pub target_vel_y: f32,
}

/// 强效硫块间歇泉工作模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GeyserMode {
    /// 无热源休眠态，向附近散发毒气（反胃）。
    DormantToxic,
    /// 下方为岩浆块，按周期喷发。
    Periodic,
    /// 下方为熔岩，持续喷发（可配合发射器倒收熔岩控制开关）。
    Continuous,
}

/// 间歇泉在指定时刻的状态快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeyserState {
    /// 当前热源决定的工作模式。
    pub mode: GeyserMode,
    /// 上方紧邻的连续水源深度（0..=[`GEYSER_MAX_WATER_DEPTH`]）。
    pub water_depth: u8,
    /// 当前时刻是否正在喷发。
    pub erupting: bool,
    /// 喷发时的推升高度（格，未喷发时为 0，最高 [`GEYSER_MAX_LIFT_HEIGHT`]）。
    pub lift_height: u8,
    /// 是否散发反胃毒气。
    pub emits_toxic_gas: bool,
}

/// 以 64 位安全加法偏移 [`BlockPos`]；溢出时返回 `None`。
pub(crate) fn checked_shift(pos: BlockPos, dx: Coord, dy: Coord, dz: Coord) -> Option<BlockPos> {
    Some(BlockPos::new(
        pos.x.checked_add(dx)?,
        pos.y.checked_add(dy)?,
        pos.z.checked_add(dz)?,
    ))
}

/// 判断方块是否为岩浆块。
pub fn is_magma_block(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id).is_some_and(|d| d.name == MAGMA_BLOCK)
}

/// 判断方块是否为强效硫块。
pub fn is_dense_sulfur(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id).is_some_and(|d| d.name == DENSE_SULFUR_BLOCK)
}

/// 判断方块是否为水源（`FluidClass::Water` 且液位 8）。
pub(crate) fn is_water_source(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.fluid_class(id) == Some(FluidClass::Water) && reg.fluid(id).is_some_and(|f| f.is_source())
}

/// 判断方块是否为熔岩（任意液位）。
pub(crate) fn is_lava(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.fluid_class(id) == Some(FluidClass::Lava)
}

/// 查询 `pos` 处是否位于有效的气泡柱内，若是则返回气泡柱类型。
///
/// 规则：`pos` 本身须为水源方块，向下沿连续水源扫描不超过 [`MAX_BUBBLE_COLUMN_HEIGHT`] 格；
/// 若底部紧邻魂土系返回 `BubbleKind::Up`，紧邻岩浆块返回 `BubbleKind::Down`，否则返回 `None`。
pub fn bubble_column_at(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<BubbleKind> {
    let here = world.block(pos)?;
    if !is_water_source(reg, here) {
        return None;
    }
    let mut cursor = pos;
    for _ in 0..MAX_BUBBLE_COLUMN_HEIGHT {
        let below_pos = checked_shift(cursor, 0, -1, 0)?;
        let below = world.block(below_pos)?;
        if is_water_source(reg, below) {
            cursor = below_pos;
            continue;
        }
        if reg.def(below).is_some_and(|d| is_soul_base(&d.name)) {
            return Some(BubbleKind::Up);
        }
        if is_magma_block(reg, below) {
            return Some(BubbleKind::Down);
        }
        return None;
    }
    None
}

/// 根据气泡柱类型与潜行状态，给出实体的接触效果（补氧、灼伤与目标竖直速度）。
pub const fn bubble_contact_effect(kind: BubbleKind, sneaking: bool) -> BubbleContact {
    match kind {
        BubbleKind::Up => BubbleContact {
            kind,
            restores_oxygen: true,
            burn_damage: 0,
            target_vel_y: BUBBLE_UP_SPEED,
        },
        BubbleKind::Down => BubbleContact {
            kind,
            restores_oxygen: true,
            burn_damage: if sneaking { 0 } else { MAGMA_BURN_DAMAGE },
            target_vel_y: BUBBLE_DOWN_SPEED,
        },
    }
}

/// 按固定步长 `dt`（秒）将当前竖直速度朝气泡柱目标速度平滑推进。
pub fn bubble_step_velocity(vel_y: f32, kind: BubbleKind, dt: f32) -> f32 {
    if !vel_y.is_finite() || !dt.is_finite() || dt <= 0.0 {
        return vel_y;
    }
    let target = match kind {
        BubbleKind::Up => BUBBLE_UP_SPEED,
        BubbleKind::Down => BUBBLE_DOWN_SPEED,
    };
    let step = BUBBLE_VERTICAL_ACCEL * dt;
    let delta = target - vel_y;
    if delta.abs() <= step {
        target
    } else {
        vel_y + delta.signum() * step
    }
}

/// 判断给定间歇泉工作模式在游戏时刻 `now_ms` 是否处于喷发窗口内。
pub const fn geyser_erupting(mode: GeyserMode, now_ms: u64) -> bool {
    match mode {
        GeyserMode::DormantToxic => false,
        GeyserMode::Continuous => true,
        GeyserMode::Periodic => (now_ms % GEYSER_PERIOD_MS) < GEYSER_ERUPT_DURATION_MS,
    }
}

/// 将上方连续水深（1..=4 格）线性映射为喷发推升高度（5..=20 格；0 水深返回 0）。
pub const fn geyser_lift_height(water_depth: u8) -> u8 {
    let clamped = if water_depth > GEYSER_MAX_WATER_DEPTH {
        GEYSER_MAX_WATER_DEPTH
    } else {
        water_depth
    };
    clamped * (GEYSER_MAX_LIFT_HEIGHT / GEYSER_MAX_WATER_DEPTH)
}

/// 查询 `pos` 处强效硫块间歇泉在游戏时刻 `now_ms` 的完整状态；若 `pos` 不是强效硫块则返回 `None`。
pub fn geyser_state_at(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    now_ms: u64,
) -> Option<GeyserState> {
    let here = world.block(pos)?;
    if !is_dense_sulfur(reg, here) {
        return None;
    }
    let mode = match checked_shift(pos, 0, -1, 0).and_then(|p| world.block(p)) {
        Some(below) if is_lava(reg, below) => GeyserMode::Continuous,
        Some(below) if is_magma_block(reg, below) => GeyserMode::Periodic,
        _ => GeyserMode::DormantToxic,
    };
    let mut water_depth = 0u8;
    let mut cursor = pos;
    for _ in 0..GEYSER_MAX_WATER_DEPTH {
        let Some(above_pos) = checked_shift(cursor, 0, 1, 0) else {
            break;
        };
        match world.block(above_pos) {
            Some(id) if is_water_source(reg, id) => {
                water_depth += 1;
                cursor = above_pos;
            }
            _ => break,
        }
    }
    let erupting = water_depth > 0 && geyser_erupting(mode, now_ms);
    let lift_height = if erupting {
        geyser_lift_height(water_depth)
    } else {
        0
    };
    let emits_toxic_gas = mode == GeyserMode::DormantToxic;
    Some(GeyserState {
        mode,
        water_depth,
        erupting,
        lift_height,
        emits_toxic_gas,
    })
}
