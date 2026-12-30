//! 多种子批跑指标、阶段分布与门禁结果的数据结构。

use mw_world::Coord;
use std::collections::BTreeMap;

/// 默认的 5 个固定多样化验证种子。
pub const DEFAULT_SEEDS: &[i64] = &[2026, 1337, 4242, 7777, 9001];

/// 单个里程碑的运行记录。
#[derive(Clone, Debug, PartialEq)]
pub struct StageMetric {
    /// 所属时代。
    pub era: String,
    /// 里程碑名。
    pub name: String,
    /// 游戏时间耗时（秒）。
    pub game_secs: f64,
    /// 墙钟耗时（秒）。
    pub wall_secs: f64,
    /// 是否达成。
    pub done: bool,
    /// 失败原因。
    pub stuck: Option<String>,
    /// 卡住位置格子坐标。
    pub stuck_pos: Option<[Coord; 3]>,
    /// 这一段死了几次。
    pub deaths: u32,
    /// 这一段被服务端拉回几次。
    pub pulled: u64,
}

/// 单个种子的单次尝试结果。
#[derive(Clone, Debug, PartialEq)]
pub struct AttemptOutcome {
    /// 第几次尝试（从 1 开始）。
    pub attempt: u32,
    /// 是否达成目标里程碑。
    pub passed: bool,
    /// 累计游戏时间（秒）。
    pub game_secs: f64,
    /// 累计墙钟时间（秒）。
    pub wall_secs: f64,
    /// 失败或卡住所在里程碑。
    pub stuck_stage: Option<String>,
    /// 失败或卡住原因。
    pub stuck_reason: Option<String>,
    /// 失败或卡住时的玩家所在格子坐标。
    pub stuck_pos: Option<[Coord; 3]>,
    /// 各里程碑明细。
    pub stages: Vec<StageMetric>,
}

/// 单个世界种子（含重试）的汇总结果。
#[derive(Clone, Debug, PartialEq)]
pub struct SeedResult {
    /// 世界种子。
    pub seed: i64,
    /// 目标里程碑。
    pub target: String,
    /// 是否开启 `--know-all` 全知模式。
    pub know_all: bool,
    /// 重试预算内是否至少通过一次。
    pub passed: bool,
    /// 首次尝试是否直接通过。
    pub first_try_passed: bool,
    /// 全部尝试记录。
    pub attempts: Vec<AttemptOutcome>,
}

/// 多种子验收门禁阈值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatchGate {
    /// 最低多种子最终通过率（`0.0..=1.0`）。
    pub min_pass_rate: f64,
    /// 最低多种子首次成功率（`0.0..=1.0`）。
    pub min_first_try_rate: f64,
}

impl Default for BatchGate {
    fn default() -> Self {
        Self {
            min_pass_rate: 0.8,
            min_first_try_rate: 0.6,
        }
    }
}

/// 单个里程碑的已完成样本耗时分布。
#[derive(Clone, Debug, PartialEq)]
pub struct StageTimingDist {
    /// 所属时代。
    pub era: String,
    /// 里程碑名。
    pub name: String,
    /// 已完成样本数。
    pub samples: usize,
    /// 游戏时间 P50（秒）。
    pub game_p50: f64,
    /// 游戏时间 P99（秒）。
    pub game_p99: f64,
    /// 游戏时间最大值（秒）。
    pub game_max: f64,
    /// 墙钟时间 P50（秒）。
    pub wall_p50: f64,
    /// 墙钟时间 P99（秒）。
    pub wall_p99: f64,
    /// 墙钟时间最大值（秒）。
    pub wall_max: f64,
}

/// 一条失败尝试的卡死/失败点记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StuckPoint {
    /// 世界种子。
    pub seed: i64,
    /// 第几次尝试。
    pub attempt: u32,
    /// 卡死/失败所在里程碑。
    pub stage: String,
    /// 原因描述。
    pub reason: String,
    /// 卡死时的玩家格子坐标。
    pub pos: Option<[Coord; 3]>,
}

/// 多种子批跑的汇总结果。
#[derive(Clone, Debug, PartialEq)]
pub struct BatchSummary {
    /// 参与汇总的种子总数。
    pub total_seeds: usize,
    /// 最终通过的种子数。
    pub passed_seeds: usize,
    /// 首次尝试即通过的种子数。
    pub first_try_passed_seeds: usize,
    /// 最终通过率。
    pub pass_rate: f64,
    /// 首次成功率。
    pub first_try_rate: f64,
    /// 本次门禁阈值。
    pub gate: BatchGate,
    /// 门禁是否通过。
    pub gate_passed: bool,
    /// 按种子升序排列的明细结果。
    pub seeds: Vec<SeedResult>,
    /// 各已完成里程碑的耗时分布。
    pub stages: Vec<StageTimingDist>,
    /// 各失败阶段计数。
    pub stuck_by_stage: BTreeMap<String, usize>,
    /// 全部失败尝试的卡死点列表。
    pub stuck_points: Vec<StuckPoint>,
}
