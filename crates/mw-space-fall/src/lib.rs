//! 附着空间（轨道大环、旋转居住舱、方块载具）重力方块真实物理下落纯规则库。
//!
//! 本包无图形、无运行时、无外部求解器句柄，与 `mw-physics`、`mw-space-walk`、`mw-drops`
//! 共用同一套参考系样本（[`mw_physics::FrameSample`]）与库仑接触摩擦求解器，不写死 `-Y`
//! 或主世界特判：
//! - 120 Hz 有理固定物理步（`dt = 1/120` 秒，6 步 = 50 ms）；
//! - 直格空间直接由 `mw_physics::frame_accel` 驱动，弯曲环面经 `restore_ring_state`
//!   → `frame_accel` → `project_to_grid` 还原真实半径与正交基底；
//! - 局部有效加速度低于 [`MIN_TRIGGER_ACCEL`] 时保持失重悬停，参考系加速或启转后自动唤醒；
//! - 面向宿主 `Space` 真实体素与不可建环骨架做连续轴向扫掠碰撞（严防擦边卡滞）与库仑摩擦；
//! - 停稳后原子写回宿主 `Space`，遇非整格阻挡输出 [`BrokenBlock`]，越出边界或宿主移除时
//!   经 `mw_physics::leave_frame` 输出 [`ExitedBody`]（含外层位姿与切向速度）。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod codec_io;
mod collide;
mod math;
mod settle;
mod sim;
mod trigger;
mod types;

pub use codec::{decode_v1, encode_v1, CODEC_VERSION};
pub use math::local_accel_at;
pub use sim::SpaceFall;
pub use types::{
    BodyCell, BrokenBlock, CodecError, ExitedBody, FallingBody, SettledBlock, SpaceEnv,
    StepOutcome, MAX_BODIES_PER_SPACE, MAX_CLUSTER_CELLS, MAX_STEPS_PER_ADVANCE, MIN_TRIGGER_ACCEL,
    REST_STEPS_TO_SETTLE,
};
