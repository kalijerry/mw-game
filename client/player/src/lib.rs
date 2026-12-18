//! 第一人称玩家手感：固定步长移动、体素碰撞、射线、挖掘、放置和快捷栏。
//!
//! 本包只依赖 `glam`。世界通过 [`VoxelView`] 只读访问，玩家不直接写世界，
//! 挖掘和放置以命令形式在 [`FrameOutput`] 中交给唯一写入者。所有手感参数
//! 都在 [`PlayerConfig`] 里。

pub mod body;
pub mod clock;
pub mod collide;
pub mod config;
pub mod hotbar;
pub mod input;
pub mod interact;
pub mod look;
pub mod mining;
pub mod movement;
pub mod player;
pub mod ray;
pub mod testing;
pub mod voxel;

pub use body::{Body, Landing, StepReport};
pub use clock::FixedClock;
pub use collide::Aabb;
pub use config::PlayerConfig;
pub use hotbar::Hotbar;
pub use input::{FrameInput, MoveInput};
pub use interact::{right_click, RepeatTimer, UseAction};
pub use look::Look;
pub use mining::{crack_stage, Mining, MiningEvent};
pub use player::{Camera, FrameOutput, Player};
pub use ray::{raycast, Hit};
pub use voxel::{Medium, VoxelView};
