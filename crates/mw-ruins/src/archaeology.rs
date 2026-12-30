//! 考古刷掘纯底座状态规则：可疑沙块/砂砾、易碎损毁、渐进清灰与确定性出土。
//!
//! 仅依赖世界种子、64 位 [`BlockPos`] 坐标与游戏刻数，不含墙钟或客户端表现。

use mw_world::BlockPos;
use mw_worldgen::hash::{below, hash3};

const ARCHAEOLOGY_SALT: u32 = 0x4152_4348;

/// 默认完成刷掘所需的游戏刻数（4 个清灰阶段，每阶段 24 刻）。
pub const DEFAULT_BRUSH_REQUIRED_TICKS: u32 = 96;

/// 默认松手后每空转游戏刻回退的清灰进度。
pub const DEFAULT_IDLE_DECAY_PER_TICK: u32 = 2;

const POTTERY_SHERDS: [&str; 8] = [
    "arch_sherd",
    "anvil_sherd",
    "crest_sherd",
    "dune_sherd",
    "hearth_sherd",
    "leaf_sherd",
    "loom_sherd",
    "tide_sherd",
];

const ARMOR_TRIMS: [&str; 4] = ["dune_trim", "grove_trim", "tide_trim", "vault_trim"];
const ANCIENT_EGGS: [&str; 2] = ["moss_egg", "shell_egg"];
const MUSIC_DISCS: [&str; 2] = ["echo_disc", "relic_disc"];
const GEMS: [&str; 4] = ["amber_gem", "cobalt_gem", "jade_gem", "quartz_gem"];

/// 可疑考古方块材质。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SuspiciousMaterial {
    /// 可疑沙块。
    SuspiciousSand,
    /// 可疑砂砾。
    SuspiciousGravel,
}

impl SuspiciousMaterial {
    /// 返回材质对应的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::SuspiciousSand => "suspicious_sand",
            Self::SuspiciousGravel => "suspicious_gravel",
        }
    }

    /// 考古方块均易碎：跌落或错挖会直接损毁内藏宝物。
    pub const fn is_fragile(self) -> bool {
        true
    }
}

/// 考古出土物分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExcavationDrop {
    /// 陶片碎片及对应物品短名。
    PotterySherd(&'static str),
    /// 护甲纹饰模板及对应物品短名。
    ArmorTrimTemplate(&'static str),
    /// 古老蛋及对应物品短名。
    AncientEgg(&'static str),
    /// 唱片及对应物品短名。
    MusicDisc(&'static str),
    /// 宝石及对应物品短名。
    Gem(&'static str),
}

impl ExcavationDrop {
    /// 返回出土物所属大类的稳定英文短名。
    pub const fn category_slug(self) -> &'static str {
        match self {
            Self::PotterySherd(_) => "pottery_sherd",
            Self::ArmorTrimTemplate(_) => "armor_trim_template",
            Self::AncientEgg(_) => "ancient_egg",
            Self::MusicDisc(_) => "music_disc",
            Self::Gem(_) => "gem",
        }
    }

    /// 返回具体出土物品的稳定英文短名。
    pub const fn item_slug(self) -> &'static str {
        match self {
            Self::PotterySherd(id)
            | Self::ArmorTrimTemplate(id)
            | Self::AncientEgg(id)
            | Self::MusicDisc(id)
            | Self::Gem(id) => id,
        }
    }
}

/// 考古方块损毁原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BreakCause {
    /// 使用错误工具强行挖掘。
    WrongTool,
    /// 方块跌落撞击。
    FallImpact,
    /// 流体冲刷破坏。
    FluidWash,
}

/// 考古方块生命周期状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SiteStatus {
    /// 完好未出土。
    Intact,
    /// 已刷掘完成并出土。
    Unearthed,
    /// 已损毁且内藏宝物作废。
    Shattered,
}

/// 刷掘推进结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrushOutcome {
    /// 仍在清灰中。
    InProgress {
        /// 当前累计清灰刻数。
        progress_ticks: u32,
        /// 完成出土所需的总刻数。
        required_ticks: u32,
        /// 当前量化清灰阶段（`0..=3`）。
        stage: u8,
    },
    /// 本次刷掘完成并产出宝物。
    Unearthed(ExcavationDrop),
    /// 该方块先前已出土为空。
    AlreadyEmpty,
    /// 该方块已损毁。
    Shattered,
}

/// 单个可疑方块的刷掘状态机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchaeologySiteState {
    /// 方块世界坐标。
    pub pos: BlockPos,
    /// 可疑材质类型。
    pub material: SuspiciousMaterial,
    /// 决定出土结果的种子。
    pub seed: i64,
    /// 完成刷掘所需的总刻数。
    pub required_ticks: u32,
    /// 当前累计清灰刻数。
    pub progress_ticks: u32,
    /// 松手后每空转游戏刻回退的进度刻数。
    pub idle_decay_per_tick: u32,
    /// 当前生命周期状态。
    pub status: SiteStatus,
}

impl ArchaeologySiteState {
    /// 创建处于完好状态且使用默认刷掘刻数与回退速率的状态机。
    pub const fn new(pos: BlockPos, material: SuspiciousMaterial, seed: i64) -> Self {
        Self {
            pos,
            material,
            seed,
            required_ticks: DEFAULT_BRUSH_REQUIRED_TICKS,
            progress_ticks: 0,
            idle_decay_per_tick: DEFAULT_IDLE_DECAY_PER_TICK,
            status: SiteStatus::Intact,
        }
    }

    /// 覆盖完成刷掘所需的刻数（为 0 时钳制为 1）。
    pub const fn with_required_ticks(mut self, required_ticks: u32) -> Self {
        self.required_ticks = if required_ticks == 0 {
            1
        } else {
            required_ticks
        };
        self
    }

    /// 量化清灰阶段（0..=3）。
    pub const fn stage(&self) -> u8 {
        if self.required_ticks == 0 {
            return 3;
        }
        let scaled = (self.progress_ticks as u64).saturating_mul(4) / (self.required_ticks as u64);
        if scaled >= 3 {
            3
        } else {
            scaled as u8
        }
    }

    /// 持续使用刷子推进 `ticks` 游戏刻。
    pub fn brush_tick(&mut self, ticks: u32) -> BrushOutcome {
        match self.status {
            SiteStatus::Unearthed => return BrushOutcome::AlreadyEmpty,
            SiteStatus::Shattered => return BrushOutcome::Shattered,
            SiteStatus::Intact => {}
        }
        self.progress_ticks = self.progress_ticks.saturating_add(ticks);
        if self.progress_ticks >= self.required_ticks {
            self.progress_ticks = self.required_ticks;
            self.status = SiteStatus::Unearthed;
            let drop = roll_excavation_drop(self.seed, self.pos, self.material);
            BrushOutcome::Unearthed(drop)
        } else {
            BrushOutcome::InProgress {
                progress_ticks: self.progress_ticks,
                required_ticks: self.required_ticks,
                stage: self.stage(),
            }
        }
    }

    /// 玩家松手未继续刷掘时按游戏刻回退清灰进度。
    pub fn release_tick(&mut self, idle_ticks: u32) -> BrushOutcome {
        match self.status {
            SiteStatus::Unearthed => return BrushOutcome::AlreadyEmpty,
            SiteStatus::Shattered => return BrushOutcome::Shattered,
            SiteStatus::Intact => {}
        }
        let decay = idle_ticks.saturating_mul(self.idle_decay_per_tick);
        self.progress_ticks = self.progress_ticks.saturating_sub(decay);
        BrushOutcome::InProgress {
            progress_ticks: self.progress_ticks,
            required_ticks: self.required_ticks,
            stage: self.stage(),
        }
    }

    /// 硬中断（如切换目标方块）时清零当前清灰进度。
    pub fn reset_progress(&mut self) {
        if self.status == SiteStatus::Intact {
            self.progress_ticks = 0;
        }
    }

    /// 错挖、跌落或水流冲刷触发易碎损毁，内藏宝物作废。
    pub fn break_or_drop(&mut self, _cause: BreakCause) -> BrushOutcome {
        match self.status {
            SiteStatus::Unearthed => BrushOutcome::AlreadyEmpty,
            SiteStatus::Shattered => BrushOutcome::Shattered,
            SiteStatus::Intact => {
                self.status = SiteStatus::Shattered;
                self.progress_ticks = 0;
                BrushOutcome::Shattered
            }
        }
    }
}

/// 根据种子、世界坐标与可疑材质确定性抽取一件出土物。
pub fn roll_excavation_drop(
    seed: i64,
    pos: BlockPos,
    material: SuspiciousMaterial,
) -> ExcavationDrop {
    let salt = ARCHAEOLOGY_SALT ^ (material as u32);
    let category_hash = hash3(seed, salt, pos.x, pos.y, pos.z);
    let pick_hash = hash3(seed, salt ^ 0x9E37_79B9, pos.x, pos.y, pos.z);
    let bucket = below(category_hash, 100);
    match bucket {
        0..=44 => ExcavationDrop::PotterySherd(
            POTTERY_SHERDS[below(pick_hash, POTTERY_SHERDS.len() as u64) as usize],
        ),
        45..=64 => ExcavationDrop::Gem(GEMS[below(pick_hash, GEMS.len() as u64) as usize]),
        65..=82 => ExcavationDrop::ArmorTrimTemplate(
            ARMOR_TRIMS[below(pick_hash, ARMOR_TRIMS.len() as u64) as usize],
        ),
        83..=92 => ExcavationDrop::AncientEgg(
            ANCIENT_EGGS[below(pick_hash, ANCIENT_EGGS.len() as u64) as usize],
        ),
        _ => ExcavationDrop::MusicDisc(
            MUSIC_DISCS[below(pick_hash, MUSIC_DISCS.len() as u64) as usize],
        ),
    }
}
