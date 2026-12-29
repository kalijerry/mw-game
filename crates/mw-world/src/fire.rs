//! 火焰（`base:fire`）与低温蓝焰（`base:soul_fire`）规则：可燃蔓延、燃尽、降雨扑灭与规则门控。
//!
//! 只依赖世界读取接口、方块注册表和整数游戏毫秒，不读墙钟、不起线程。
//! 蔓延、燃尽与熔岩引燃均由世界种子与步序号确定性驱动，并统一受 `doFireTick` 规则门控。
//! 低温蓝焰坐落在魂土系方块上时永久燃烧且伤害高于普通火焰，不受降雨扑灭。

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{BlockPos, Face};
use crate::world::BlockAccess;

mod step;
pub use step::fire_step;
pub(crate) use step::{mix, sample_columns};

/// 普通火焰方块名。
pub const FIRE_BLOCK: &str = "base:fire";
/// 低温蓝焰方块名（在魂土系上永久燃烧且更高伤）。
pub const SOUL_FIRE_BLOCK: &str = "base:soul_fire";
/// 预留的火焰推进游戏规则名（待全局规则模块合入后直接映射）。
pub const DO_FIRE_TICK_RULE: &str = "doFireTick";
/// 两次火焰推进之间的游戏毫秒。
pub const FIRE_STEP_MS: u64 = 1_000;
/// 普通火焰单次接触伤害。
pub const FIRE_DAMAGE_NORMAL: u32 = 1;
/// 低温蓝焰单次接触伤害。
pub const FIRE_DAMAGE_SOUL: u32 = 2;
/// 离火后持续灼烧时长（毫秒）。
pub const FIRE_BURN_MS: u32 = 8_000;
/// 单次推进最多补几步。
const CATCH_UP: u64 = 10;
/// 单个区块柱每多少步轮到一次。
const PERIOD: u64 = 8;
/// 每次轮到抽样的列数。
const BATCH: u64 = 8;
/// 魂土系基底方块名。
pub const SOUL_BASE_BLOCKS: &[&str] = &["base:soul_soil", "base:soul_sand"];

/// 点火来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgniteSource {
    /// 引燃器或手动点火。
    Igniter,
    /// 熔岩高温引燃。
    Lava,
    /// 雷暴雷击引燃。
    Lightning,
}

/// 方块可燃属性（值越大越易点燃或烧毁）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flammability {
    /// 被邻近火焰引燃的倾向（0..=100）。
    pub ignition: u8,
    /// 着火后被燃尽消失的倾向（0..=100）。
    pub burn: u8,
}

/// 火焰规则步进上下文。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FireStepCtx {
    /// 是否启用火焰蔓延、燃尽与自然扑灭（对应 `doFireTick`）。
    pub do_fire_tick: bool,
    /// 当前世界是否正在降水。
    pub raining: bool,
}

impl Default for FireStepCtx {
    fn default() -> Self {
        Self {
            do_fire_tick: true,
            raining: false,
        }
    }
}

/// 可扩展的本地火焰规则门控钩子（预留给 `doFireTick` 规则接管）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FireRuleGate {
    enabled: bool,
}

impl Default for FireRuleGate {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl FireRuleGate {
    /// 按初始开关构造门控钩子。
    pub const fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    /// 更新 `doFireTick` 开关。
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 查询当前是否允许火焰推进。
    pub const fn is_enabled(self) -> bool {
        self.enabled
    }
}

/// 查询方块名对应的可燃属性；不可燃方块返回 `None`。
pub fn flammability(name: &str) -> Option<Flammability> {
    let short = name.strip_prefix("base:").unwrap_or(name);
    if short == "planks" || short.starts_with("planks_") || short.ends_with("_planks") {
        return Some(Flammability {
            ignition: 5,
            burn: 20,
        });
    }
    if short == "log" || short.starts_with("log_") || short.ends_with("_log") {
        return Some(Flammability {
            ignition: 5,
            burn: 5,
        });
    }
    if short == "leaves" || short.starts_with("leaves_") {
        return Some(Flammability {
            ignition: 30,
            burn: 60,
        });
    }
    if short == "wool" || short == "cloth" || short.starts_with("cloth_") {
        return Some(Flammability {
            ignition: 30,
            burn: 60,
        });
    }
    if short == "fence_wood" || short.starts_with("fence_gate_wood") || short == "pen_fence" {
        return Some(Flammability {
            ignition: 5,
            burn: 20,
        });
    }
    None
}

/// 方块名是否为魂土系基底（托住永久低温蓝焰）。
pub fn is_soul_base(name: &str) -> bool {
    SOUL_BASE_BLOCKS.contains(&name)
}

/// 方块名是否为火焰（含普通火焰与低温蓝焰）。
pub fn is_fire_name(name: &str) -> bool {
    name == FIRE_BLOCK || name == SOUL_FIRE_BLOCK
}

/// 按火焰方块名返回接触伤害点数。
pub fn fire_damage_for(name: &str) -> u32 {
    if name == SOUL_FIRE_BLOCK {
        FIRE_DAMAGE_SOUL
    } else if name == FIRE_BLOCK {
        FIRE_DAMAGE_NORMAL
    } else {
        0
    }
}

/// 判断 `pos` 处的火焰是否处于永久燃烧状态（低温蓝焰在魂土系上）。
pub fn is_permanent_fire(world: &dyn BlockAccess, reg: &dyn BlockRegistry, pos: BlockPos) -> bool {
    let Some(id) = world.block(pos) else {
        return false;
    };
    let name = reg.def(id).map(|d| d.name.as_str()).unwrap_or("");
    if name != SOUL_FIRE_BLOCK {
        return false;
    }
    world
        .block(pos.neighbor(Face::NegY))
        .and_then(|b| reg.def(b))
        .is_some_and(|d| is_soul_base(&d.name))
}

/// 按基底决定在 `pos` 点燃时应生成的火焰方块（魂土系上生成蓝焰）。
pub fn ignition_block(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<BlockId> {
    let under_soul = world
        .block(pos.neighbor(Face::NegY))
        .and_then(|b| reg.def(b))
        .is_some_and(|d| is_soul_base(&d.name));
    if under_soul {
        reg.lookup(SOUL_FIRE_BLOCK)
            .or_else(|| reg.lookup(FIRE_BLOCK))
    } else {
        reg.lookup(FIRE_BLOCK)
    }
}

/// 尝试在 `pos` 处由指定来源引燃；目标必须是空气且具备可燃邻格或实体底座。
pub fn ignite_at(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    _source: IgniteSource,
) -> Option<(BlockPos, BlockId)> {
    if world.block(pos) != Some(AIR) {
        return None;
    }
    let supported = world
        .block(pos.neighbor(Face::NegY))
        .is_some_and(|b| reg.is_solid(b))
        || has_flammable_neighbor(world, reg, pos);
    if !supported {
        return None;
    }
    ignition_block(world, reg, pos).map(|fire| (pos, fire))
}

/// 时钟从 `from_ms` 推进到 `to_ms` 时需结算的火焰步序号（带补算上限）。
pub fn fire_steps(from_ms: u64, to_ms: u64) -> std::ops::Range<u64> {
    let end = to_ms / FIRE_STEP_MS + 1;
    let start = (from_ms / FIRE_STEP_MS + 1).max(end.saturating_sub(CATCH_UP));
    start.min(end)..end
}

pub(crate) fn block_flammability(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<Flammability> {
    world
        .block(pos)
        .and_then(|b| reg.def(b))
        .and_then(|d| flammability(&d.name))
}

pub(crate) fn has_flammable_neighbor(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> bool {
    Face::ALL
        .iter()
        .any(|&f| block_flammability(world, reg, pos.neighbor(f)).is_some())
}

pub(crate) fn best_ignition(world: &dyn BlockAccess, reg: &dyn BlockRegistry, pos: BlockPos) -> u8 {
    Face::ALL
        .iter()
        .filter_map(|&f| block_flammability(world, reg, pos.neighbor(f)).map(|fl| fl.ignition))
        .max()
        .unwrap_or(0)
}

pub(crate) fn is_sky_exposed(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
    high: mw_coord::Coord,
) -> bool {
    (pos.y + 1..high).all(|y| {
        world
            .block(BlockPos::new(pos.x, y, pos.z))
            .is_none_or(|b| !reg.is_opaque(b))
    })
}
