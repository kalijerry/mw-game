//! 数据驱动的机器演示场景格式与确定性小世界运行器。
//!
//! 场景文件只描述摆放哪些方块、放入哪些初始物品或燃料、每步的一句话说明与镜头提示，
//! 以及每步推进的游戏毫秒数；不存放预录动画。[`SceneRunner`] 在独立的小世界里
//! 直接驱动 [`mw_machine::Factory`]、[`mw_power::Grid`] 与 [`mw_world::World`] 等
//! 真实规则库，支持按步前进、重置以及精确倒退到任意步。
//!
//! # 边界
//!
//! 本包不依赖窗口、图形、客户端运行时、线程或墙钟。回溯通过从初始状态按真实规则
//! 确定性重放到目标步实现，确保任意步骤的快照与初次顺序运行完全一致。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod actions;
mod error;
mod rules;
mod runner;
mod scene;
mod snapshot;
mod snapshot_build;
mod validate;

pub use error::SceneError;
pub use rules::SceneRules;
pub use runner::SceneRunner;
pub use scene::{
    BlockPlacement, CameraHint, DemoScene, DemoStep, ItemPlacement, ItemSlot, OrderSpec, RecipeRef,
    SceneAction, SceneBounds, MAX_SCENE_CHUNKS, SCENE_FORMAT_VERSION,
};
pub use snapshot::{
    BatchSnapshot, BlockSnapshot, DroppedItemSnapshot, GeneratorSnapshot, MachineSnapshot,
    SceneSnapshot, StorageSnapshot,
};
