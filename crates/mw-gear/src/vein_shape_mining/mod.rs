//! 通用矿脉/原木连锁挖掘与形状掘进的纯规则规划器。
//!
//! 全部使用 64 位 [`mw_coord::Coord`] 与确定性顺序（`BTreeSet` + `VecDeque`），
//! 规划结果可直接供单机与联机服务端挖掘命令复用；默认跳过容器、机器本体与玩家标记方块，
//! 并在工具剩余耐久低于保留阈值时自动停手，避免误爆镐。

pub mod config_codec;
pub mod planner;
pub mod shapes;

pub use config_codec::{
    ConfigError, VeinMiningSettings, CONFIG_MAGIC, CONFIG_VERSION, MAX_BLOCKS_CAP,
    MAX_BLOCK_ID_LEN, MAX_PROTECTED_ALLOWLIST, MAX_RESERVE_CAP, MAX_STAIR_STEPS_CAP,
};
pub use planner::{apply_mine_plan, plan_shape_mine, plan_vein_mine};
pub use shapes::{shape_cells, stair_down_cells, Cell, Facing, ShapeMode, DEFAULT_STAIR_STEPS};

/// 默认单次矿脉连锁上限。
pub const DEFAULT_VEIN_LIMIT: usize = 32;
/// 默认低耐久停手保护保留值（挖完后剩余耐久至少为此值）。
pub const DEFAULT_LOW_DURABILITY_RESERVE: u32 = 2;
/// 默认单格耐久消耗。
pub const DEFAULT_WEAR_PER_BLOCK: u32 = 1;
/// 默认单格饱食度消耗。
pub const DEFAULT_SATIETY_PER_BLOCK: u32 = 1;

/// 邻接搜索方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Adjacency {
    /// 六面邻接。
    Face6,
    /// 26 邻域（含斜角，适合不规则矿脉与原木）。
    All26,
}

/// 方块分类，用于连锁资格判断与防误挖保护。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockKind {
    /// 普通方块。
    Normal,
    /// 矿石，允许参与矿脉连锁。
    Ore,
    /// 原木，允许参与伐木连锁。
    Log,
    /// 容器（默认跳过）。
    Container,
    /// 机器本体（默认跳过）。
    Machine,
    /// 玩家标记方块（默认跳过）。
    Marked,
}

impl BlockKind {
    /// 是否属于默认保护、不应误挖的特殊方块。
    pub fn is_protected(self) -> bool {
        matches!(
            self,
            BlockKind::Container | BlockKind::Machine | BlockKind::Marked
        )
    }

    /// 是否允许作为矿脉/原木连锁目标。
    pub fn is_vein_eligible(self) -> bool {
        matches!(self, BlockKind::Ore | BlockKind::Log)
    }
}

/// 某一格方块的只读信息。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellInfo<'a> {
    /// 方块标识，连锁时要求与起点严格相同。
    pub id: &'a str,
    /// 方块分类。
    pub kind: BlockKind,
    /// 挖掘所需工具硬度等级。
    pub hardness_level: u8,
}

/// 连锁与形状挖掘的规则配置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MineConfig {
    /// 单次最多计划挖掘的格数。
    pub max_blocks: usize,
    /// 矿脉连锁的邻接模式。
    pub adjacency: Adjacency,
    /// 每格消耗的工具耐久。
    pub wear_per_block: u32,
    /// 每格消耗的饱食度。
    pub satiety_per_block: u32,
    /// 低耐久停手保护阈值（挖完后剩余耐久不得低于此值）。
    pub min_durability_reserve: u32,
    /// 是否默认跳过容器、机器本体与玩家标记方块。
    pub protect_special: bool,
    /// 当前工具可挖掘的最高硬度等级。
    pub tool_hardness: u8,
}

impl Default for MineConfig {
    fn default() -> Self {
        Self {
            max_blocks: DEFAULT_VEIN_LIMIT,
            adjacency: Adjacency::All26,
            wear_per_block: DEFAULT_WEAR_PER_BLOCK,
            satiety_per_block: DEFAULT_SATIETY_PER_BLOCK,
            min_durability_reserve: DEFAULT_LOW_DURABILITY_RESERVE,
            protect_special: true,
            tool_hardness: 1,
        }
    }
}

/// 规划时可用的耐久与饱食资源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MineResources {
    /// 当前工具剩余耐久。
    pub remaining_durability: u32,
    /// 当前玩家饱食度。
    pub satiety: u32,
}

/// 规划结束或提前停手的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// 已覆盖全部可挖目标。
    Completed,
    /// 达到单次挖掘数量上限。
    BlockLimit,
    /// 触发低耐久停手保护。
    LowDurability,
    /// 饱食度不足以继续挖掘。
    OutOfSatiety,
    /// 起点格被领地权限拒绝。
    ClaimDenied,
    /// 起点格属于受保护的特殊方块。
    ProtectedBlock,
    /// 起点格硬度超过工具等级。
    HardnessTooLow,
    /// 起点格不是矿石或原木，不触发连锁。
    NotVeinEligible,
}

/// 一次连锁或形状挖掘的规划结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinePlan {
    /// 计划挖掘的 64 位坐标列表（按确定性顺序）。
    pub targets: Vec<Cell>,
    /// 本次计划总耐久消耗。
    pub wear_cost: u32,
    /// 本次计划总饱食度消耗。
    pub satiety_cost: u32,
    /// 因保护规则跳过的方块数。
    pub skipped_protected: usize,
    /// 因领地权限拒绝跳过的方块数。
    pub skipped_denied: usize,
    /// 因工具等级不足跳过的方块数。
    pub skipped_hard: usize,
    /// 结束或停手原因。
    pub stop: StopReason,
}

impl MinePlan {
    pub(crate) fn empty() -> Self {
        Self {
            targets: Vec::new(),
            wear_cost: 0,
            satiety_cost: 0,
            skipped_protected: 0,
            skipped_denied: 0,
            skipped_hard: 0,
            stop: StopReason::Completed,
        }
    }

    pub(crate) fn record_cell(
        &mut self,
        cell: Cell,
        cfg: &MineConfig,
        rem_dur: &mut u32,
        rem_sat: &mut u32,
    ) {
        self.targets.push(cell);
        *rem_dur = rem_dur.saturating_sub(cfg.wear_per_block);
        *rem_sat = rem_sat.saturating_sub(cfg.satiety_per_block);
        self.wear_cost = self.wear_cost.saturating_add(cfg.wear_per_block);
        self.satiety_cost = self.satiety_cost.saturating_add(cfg.satiety_per_block);
    }
}
