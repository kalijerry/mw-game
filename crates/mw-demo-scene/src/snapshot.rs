//! 演示小世界的只读确定性状态快照，供界面渲染与验收比对。

use crate::scene::CameraHint;
use mw_world::Coord;
use serde::{Deserialize, Serialize};

/// 某一步结算后的完整场景状态快照。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneSnapshot {
    /// 场景标识。
    pub scene_id: String,
    /// 当前已完成步数（0 为开场初始态，`1..=total_steps` 对应已执行前若干步）。
    pub step_index: usize,
    /// 场景总步数。
    pub total_steps: usize,
    /// 当前小世界游戏时钟（毫秒）。
    pub clock_ms: u64,
    /// 当前激活步骤的一句话说明；初始态为 `None`。
    pub caption: Option<String>,
    /// 当前激活步骤的镜头提示；初始态回退为第一步镜头。
    pub camera: Option<CameraHint>,
    /// 边界内全部非空气方块，按坐标升序排列。
    pub blocks: Vec<BlockSnapshot>,
    /// 全部机器状态，按坐标升序排列。
    pub machines: Vec<MachineSnapshot>,
    /// 全部发电机状态，按坐标升序排列。
    pub generators: Vec<GeneratorSnapshot>,
    /// 全部储能设备状态，按坐标升序排列。
    pub storages: Vec<StorageSnapshot>,
    /// 拆改方块步骤中退回的掉落物记录。
    pub dropped_items: Vec<DroppedItemSnapshot>,
}

/// 单个非空气方块快照。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockSnapshot {
    /// 世界方块坐标。
    pub pos: [Coord; 3],
    /// 方块注册名。
    pub block: String,
}

/// 单个在制批次快照。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchSnapshot {
    /// 批次序号。
    pub seq: u64,
    /// 配方数字编号。
    pub recipe_id: u32,
    /// 当前已推进的游戏毫秒数。
    pub progress_ms: u64,
    /// 本批总耗时（游戏毫秒）。
    pub duration_ms: u64,
    /// 本批功耗（单位/秒）。
    pub power: u64,
}

/// 单台机器的运行状态快照。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineSnapshot {
    /// 机器方块坐标。
    pub pos: [Coord; 3],
    /// 方块注册名。
    pub block: String,
    /// 机器等级。
    pub tier: u8,
    /// 机器当前状态说明。
    pub status: String,
    /// 输入槽现货（物品键与数量，升序）。
    pub inputs: Vec<(String, u32)>,
    /// 输出槽现货（物品键与数量，升序）。
    pub outputs: Vec<(String, u32)>,
    /// 输出槽已为在制批次预留的容量（物品键与数量，升序）。
    pub reserved_outputs: Vec<(String, u32)>,
    /// 正在执行的批次。
    pub active_batches: Vec<BatchSnapshot>,
    /// 待开工剩余批数。
    pub remaining_batches: u64,
    /// 累计消耗能量（毫单位）。
    pub energy_used: u64,
}

/// 单台发电机的状态快照。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratorSnapshot {
    /// 发电机方块坐标。
    pub pos: [Coord; 3],
    /// 方块注册名。
    pub block: String,
    /// 最大输出功率（单位/秒）。
    pub max_output: u64,
    /// 当前输出功率（单位/秒）。
    pub output: u64,
    /// 当前燃料余量（毫单位）。
    pub fuel: u64,
    /// 燃料槽容量（毫单位）。
    pub fuel_cap: u64,
    /// 是否为无需燃料的能源。
    pub free: bool,
    /// 停机原因（若有）。
    pub stall: Option<String>,
}

/// 单个储能设备的状态快照。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageSnapshot {
    /// 储能方块坐标。
    pub pos: [Coord; 3],
    /// 方块注册名。
    pub block: String,
    /// 当前蓄电量（毫单位）。
    pub stored: u64,
    /// 最大蓄电容量（毫单位）。
    pub capacity: u64,
    /// 当前充电功率（单位/秒）。
    pub charge_rate: u64,
    /// 当前放电功率（单位/秒）。
    pub discharge_rate: u64,
}

/// 拆改方块时退回的物品记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DroppedItemSnapshot {
    /// 掉落发生的方块坐标。
    pub pos: [Coord; 3],
    /// 物品键。
    pub item: String,
    /// 物品数量。
    pub count: u32,
}
