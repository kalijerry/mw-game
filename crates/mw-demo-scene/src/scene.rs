//! 数据驱动的演示场景格式定义与 JSON 序列化入口。

use crate::error::SceneError;
use crate::validate::validate_scene;
use mw_world::{BlockPos, ChunkPos, Coord};
use serde::{Deserialize, Serialize};

/// 当前支持的场景格式版本号。
pub const SCENE_FORMAT_VERSION: u32 = 1;

/// 单个演示场景最多覆盖的区块数量，防止错误边界导致过多内存分配。
pub const MAX_SCENE_CHUNKS: u64 = 64;

fn default_version() -> u32 {
    SCENE_FORMAT_VERSION
}

/// 一份完整的机器演示场景定义。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DemoScene {
    /// 场景格式版本号，目前固定为 [`SCENE_FORMAT_VERSION`]。
    #[serde(default = "default_version")]
    pub version: u32,
    /// 场景稳定标识。
    pub id: String,
    /// 场景短标题。
    pub title: String,
    /// 本场景演示的目标方块或物品键。
    pub subject: String,
    /// 相关的下一个场景标识（可选）。
    #[serde(default)]
    pub next_scene: Option<String>,
    /// 独立小世界的含端点方块坐标边界。
    pub bounds: SceneBounds,
    /// 开场时摆放的方块列表。
    #[serde(default)]
    pub initial_blocks: Vec<BlockPlacement>,
    /// 开场时填入机器或发电机的物品与燃料。
    #[serde(default)]
    pub initial_items: Vec<ItemPlacement>,
    /// 开场时下达的机器配方订单。
    #[serde(default)]
    pub initial_orders: Vec<OrderSpec>,
    /// 有序演示步骤。
    pub steps: Vec<DemoStep>,
}

/// 小世界的轴对齐方块坐标范围（包含 `min` 和 `max` 两端）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneBounds {
    /// 最小角方块坐标。
    pub min: [Coord; 3],
    /// 最大角方块坐标。
    pub max: [Coord; 3],
}

/// 单个方块的摆放记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockPlacement {
    /// 世界方块坐标。
    pub pos: [Coord; 3],
    /// 方块注册名（例如 `base:crusher`）。
    pub block: String,
}

/// 初始或步内投放物品的目标槽位类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemSlot {
    /// 机器输入槽。
    Input,
    /// 机器输出槽。
    Output,
    /// 发电机燃料槽。
    Fuel,
}

/// 往方块里投放物品或燃料的记录。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemPlacement {
    /// 目标方块坐标。
    pub pos: [Coord; 3],
    /// 目标槽位类别。
    pub slot: ItemSlot,
    /// 物品键。
    pub item: String,
    /// 投放数量。
    pub count: u32,
}

/// 在场景中引用真实机器配方的方式。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum RecipeRef {
    /// 按机器配方数字编号匹配。
    Id(u32),
    /// 按配方注册表的字符串标识匹配（例如 `crush_copper_ore`）。
    Key(String),
    /// 按产出物品键匹配该机器的第一条匹配配方。
    Output(String),
}

/// 给机器下达生产订单的描述。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderSpec {
    /// 机器方块坐标。
    pub pos: [Coord; 3],
    /// 要执行的真实配方引用。
    pub recipe: RecipeRef,
    /// 订单批数。
    pub batches: u64,
    /// 配方档位索引，默认 0。
    #[serde(default)]
    pub mode: usize,
}

/// 某一步给界面提供的镜头提示。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraHint {
    /// 镜头注视的方块坐标。
    pub focus: [Coord; 3],
    /// 水平偏航角（度）。
    pub yaw_deg: f32,
    /// 俯仰角（度）。
    pub pitch_deg: f32,
    /// 与注视点的距离。
    pub distance: f32,
    /// 可选的高亮方块坐标列表。
    #[serde(default)]
    pub highlight: Vec<[Coord; 3]>,
}

/// 某一步开始推进前对小世界施加的操作。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SceneAction {
    /// 在指定位置摆放方块。
    PlaceBlock {
        /// 世界方块坐标。
        pos: [Coord; 3],
        /// 方块注册名。
        block: String,
    },
    /// 移除指定位置的方块（替换为空气）。
    RemoveBlock {
        /// 世界方块坐标。
        pos: [Coord; 3],
    },
    /// 往机器或发电机放入物品或燃料。
    InsertItem {
        /// 目标方块坐标。
        pos: [Coord; 3],
        /// 目标槽位类别。
        slot: ItemSlot,
        /// 物品键。
        item: String,
        /// 投放数量。
        count: u32,
    },
    /// 给机器下达或替换配方订单。
    SetOrder {
        /// 机器方块坐标。
        pos: [Coord; 3],
        /// 真实配方引用。
        recipe: RecipeRef,
        /// 订单批数。
        batches: u64,
        /// 配方档位索引，默认 0。
        #[serde(default)]
        mode: usize,
    },
    /// 取消机器待开工订单（已在制批次照常完成）。
    CancelOrder {
        /// 机器方块坐标。
        pos: [Coord; 3],
    },
}

/// 演示场景中的一步。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DemoStep {
    /// 步骤稳定标识。
    pub id: String,
    /// 本步的一句话说明。
    pub caption: String,
    /// 本步的镜头提示。
    pub camera: CameraHint,
    /// 本步开始前执行的世界或设备操作。
    #[serde(default)]
    pub actions: Vec<SceneAction>,
    /// 本步推进的游戏毫秒数。
    #[serde(default)]
    pub advance_ms: u64,
    /// 可选的时间切片毫秒数；留空时直接推进整步。
    #[serde(default)]
    pub slice_ms: Option<u64>,
}

impl SceneBounds {
    /// 判断 `min <= max` 并计算覆盖的区块数量（超出 `u64` 时返回 `None`）。
    pub fn chunk_count(&self) -> Option<u64> {
        for axis in 0..3 {
            if self.min[axis] > self.max[axis] {
                return None;
            }
        }
        let lo = BlockPos::new(self.min[0], self.min[1], self.min[2]).chunk();
        let hi = BlockPos::new(self.max[0], self.max[1], self.max[2]).chunk();
        let span = |a: Coord, b: Coord| -> Option<u128> {
            (i128::from(b) - i128::from(a))
                .checked_add(1)
                .map(|v| v as u128)
        };
        let count = span(lo.x, hi.x)?
            .checked_mul(span(lo.y, hi.y)?)?
            .checked_mul(span(lo.z, hi.z)?)?;
        u64::try_from(count).ok()
    }

    /// 判断方块坐标是否落在边界内（含两端）。
    pub fn contains(&self, pos: [Coord; 3]) -> bool {
        (0..3).all(|axis| pos[axis] >= self.min[axis] && pos[axis] <= self.max[axis])
    }

    /// 按 y、z、x 升序返回边界覆盖的全部区块坐标。
    pub fn chunks(&self) -> Vec<ChunkPos> {
        let lo = BlockPos::new(self.min[0], self.min[1], self.min[2]).chunk();
        let hi = BlockPos::new(self.max[0], self.max[1], self.max[2]).chunk();
        let mut out = Vec::new();
        for cy in lo.y..=hi.y {
            for cz in lo.z..=hi.z {
                for cx in lo.x..=hi.x {
                    out.push(ChunkPos::new(cx, cy, cz));
                }
            }
        }
        out
    }
}

impl DemoScene {
    /// 从 JSON 文本反序列化并校验场景定义。
    pub fn from_json(text: &str) -> Result<Self, SceneError> {
        let scene: Self =
            serde_json::from_str(text).map_err(|e| SceneError::Json(e.to_string()))?;
        scene.validate()?;
        Ok(scene)
    }

    /// 序列化为格式化的 JSON 文本。
    pub fn to_json(&self) -> Result<String, SceneError> {
        serde_json::to_string_pretty(self).map_err(|e| SceneError::Json(e.to_string()))
    }

    /// 校验版本号、必填字段、边界范围、坐标归属及镜头参数。
    pub fn validate(&self) -> Result<(), SceneError> {
        validate_scene(self)
    }
}
