//! 演示场景校验与运行错误类型。

use mw_world::Coord;
use std::fmt;

/// 加载、校验或运行演示场景时可能出现的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneError {
    /// 场景定义不符合格式或约束。
    InvalidScene(String),
    /// 场景数据 JSON 解析或序列化失败。
    Json(String),
    /// 方块名未在当前规则集中登记。
    UnknownBlock(String),
    /// 物品键未在当前规则集中登记。
    UnknownItem(String),
    /// 配方引用在指定方块上找不到匹配配方。
    UnknownRecipe {
        /// 机器方块名称。
        block: String,
        /// 配方引用描述。
        recipe: String,
    },
    /// 方块或镜头焦点坐标超出场景边界。
    OutOfBounds([Coord; 3]),
    /// 目标步号或步内操作不合法。
    InvalidStep(String),
    /// 底层真实模拟返回错误。
    Sim(String),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScene(msg) => write!(f, "无效的演示场景：{msg}"),
            Self::Json(msg) => write!(f, "演示场景 JSON 错误：{msg}"),
            Self::UnknownBlock(name) => write!(f, "未知方块：{name}"),
            Self::UnknownItem(key) => write!(f, "未知物品：{key}"),
            Self::UnknownRecipe { block, recipe } => {
                write!(f, "方块 {block} 上找不到配方：{recipe}")
            }
            Self::OutOfBounds([x, y, z]) => write!(f, "坐标超出场景边界：[{x}, {y}, {z}]"),
            Self::InvalidStep(msg) => write!(f, "无效的演示步骤：{msg}"),
            Self::Sim(msg) => write!(f, "模拟运行失败：{msg}"),
        }
    }
}

impl std::error::Error for SceneError {}
