//! 地下洞穴机制模拟的稳定方块名、节拍常量与状态/事件类型定义。

use crate::cells::Pos;
use mw_world::BlockId;

/// 垂滴叶方块名。
pub const DRIPLEAF_BLOCK: &str = "base:dripleaf";
/// 脆冰方块名。
pub const BRITTLE_ICE_BLOCK: &str = "base:brittle_ice";
/// 冰锥方块名。
pub const ICICLE_BLOCK: &str = "base:icicle";
/// 滴水石锥方块名。
pub const DRIPSTONE_SPIKE_BLOCK: &str = "base:dripstone_spike";
/// 硫晶刺方块名。
pub const SULFUR_SPIKE_BLOCK: &str = "base:sulfur_spike";
/// 晶簇母岩方块名。
pub const BUDDING_CRYSTAL_BLOCK: &str = "base:budding_crystal";
/// 四阶段晶簇方块名（1 至 4 阶）。
pub const CRYSTAL_BUD_BLOCKS: [&str; 4] = [
    "base:crystal_bud_1",
    "base:crystal_bud_2",
    "base:crystal_bud_3",
    "base:crystal_bud_4",
];

/// 垂滴叶从平稳倾斜至半倾的延迟（游戏毫秒）。
pub const DRIPLEAF_PARTIAL_MS: u64 = 500;
/// 垂滴叶从半倾到完全翻折（可穿过）的延迟（游戏毫秒）。
pub const DRIPLEAF_FULL_MS: u64 = 1_000;
/// 垂滴叶无人踩踏后自动复位的延迟（游戏毫秒）。
pub const DRIPLEAF_RESET_MS: u64 = 5_000;
/// 脆冰开裂每阶段耗时（游戏毫秒）。
pub const BRITTLE_CRACK_STEP_MS: u64 = 300;
/// 脆冰开裂最大阶段（达到后下一阶段碎落为空气）。
pub const BRITTLE_MAX_STAGE: u8 = 2;
/// 冰锥受光照融落阈值。
pub const ICICLE_LIGHT_MELT: u8 = 5;
/// 冰锥最大悬垂长度（格）。
pub const ICICLE_MAX_LEN: usize = 5;
/// 钟乳石/硫晶刺单次坠落链最大扫描深度（格）。
pub const SPIKE_MAX_SCAN: usize = 16;
/// 冰锥在暗处向下生长一格的间隔（游戏毫秒）。
pub const ICICLE_GROW_STEP_MS: u64 = 30_000;
/// 晶簇母岩推进一阶段生长的间隔（游戏毫秒）。
pub const CRYSTAL_GROW_STEP_MS: u64 = 20_000;

/// 垂滴叶当前倾斜状态。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DripleafTilt {
    /// 平稳可站立。
    Stable = 0,
    /// 半倾斜警告态。
    Partial = 1,
    /// 完全翻折（实体可穿落）。
    Full = 2,
}

impl DripleafTilt {
    pub(crate) const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Stable),
            1 => Some(Self::Partial),
            2 => Some(Self::Full),
            _ => None,
        }
    }
}

/// 单个垂滴叶踏板的运行期倾斜与复位计时记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DripleafEntry {
    /// 当前倾斜态。
    pub tilt: DripleafTilt,
    /// 下一次倾斜推进或自动复位到期时刻（游戏毫秒）。
    pub due_ms: u64,
    /// 是否正在无人踩踏等待复位。
    pub resetting: bool,
}

/// 单块脆冰的开裂状态记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrittleIceEntry {
    /// 当前裂纹阶段（`1..=BRITTLE_MAX_STAGE`）。
    pub stage: u8,
    /// 下一裂纹推进或碎落到期时刻（游戏毫秒）。
    pub due_ms: u64,
}

/// 滴水石锥上方隔一层岩体探得的滴落流体类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DripFluid {
    /// 水滴。
    Water,
    /// 熔岩滴。
    Lava,
}

/// 洞穴物理推进产出的事件（供宿主执行伤害、粒子、音效与双端同步）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaveHazard {
    /// 悬垂冰锥、钟乳石或硫晶刺整串断裂坠落。
    FallingSpike {
        /// 坠落方块编号。
        block: BlockId,
        /// 本次脱离清除的全部坐标（自上而下）。
        cells: Vec<Pos>,
        /// 顶端起点坐标。
        top_pos: Pos,
        /// 下方首次命中的落点格坐标。
        floor_pos: Pos,
        /// 自底端到落点的垂直坠落格数。
        fall_dist: u32,
    },
    /// 脆冰开裂完毕碎落为空气。
    BrittleIceBroke {
        /// 碎落格坐标。
        pos: Pos,
    },
    /// 晶簇母岩催熟晶簇并发出风铃音。
    CrystalChime {
        /// 晶簇坐标。
        pos: Pos,
        /// 新生长阶段（`1..=4`）。
        stage: u8,
    },
}

/// 单次 [`crate::PhysicsState::advance_cave`] 的输出。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaveSimOut {
    /// 拟议写入地形的格子变更（绝对替换，位置升序）。
    pub sets: Vec<(Pos, BlockId)>,
    /// 本步产生的坠落、碎冰与晶簇风铃事件。
    pub hazards: Vec<CaveHazard>,
    /// 本步变化的垂滴叶状态（供双端同步）。
    pub dripleaf_updates: Vec<(Pos, DripleafTilt)>,
    /// 本步变化的脆冰裂纹阶段（0 表示已碎落清除）。
    pub brittle_updates: Vec<(Pos, u8)>,
}
