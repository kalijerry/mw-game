//! 舰炮规则：炮塔拼装、装填、弹道和命中，只依赖游戏时间。
//!
//! 一艘船是宿主给出的一套 [`Hull`]：局部实心格加上每一步的姿态。炮塔由座圈、炮管和
//! 装填位拼成（[`Mount`]），[`Gunnery`] 记着弹药、炮塔和在飞的炮弹，按每秒
//! [`STEP_HZ`] 步推进。打中船时给出 `mw_armor` 的 [`ShellImpact`]，装甲怎么坏由装甲规则决定。
//!
//! # 约定
//!
//! - 船体局部格 `(i, j, k)` 占 `[i, i+1) × [j, j+1) × [k, k+1)`，经 [`Pose::point_out`] 到世界。
//!   装甲拓扑要用同一套局部格。
//! - 指令在当前步生效。宿主先 [`Gunnery::advance_to`] 到指令时刻再下指令，
//!   推进分几次调用不影响结果。
//! - 联机时服务端的结果为准；客户端可用 [`Flight`] 预画弹道。
//! - 不读时钟，不认识存档、网络和画面，也不改任何方块。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod angle;
mod fire;
mod flight;
mod gunnery;
mod march;
mod mount;
mod point;
mod scene;
mod spec;
mod step;

pub use angle::{direction, sin_cos, Angle, DEGREE};
pub use fire::FireError;
pub use flight::Flight;
pub use gunnery::{Breech, CommandError, Gunnery, ShellId, Tally, Turret, TurretId};
pub use mount::{AssembleError, Facing, Mount, Part, PartKind};
pub use mw_armor::shell::{ShellImpact, ShellKind};
pub use mw_motion::Pose;
pub use point::WorldPoint;
pub use scene::{Event, Hull, HullId, Medium, Terrain};
pub use spec::{Ammo, Caliber, CaliberSpec, Round, ShellSpec, MAX_LIFE_STEPS, STEP_HZ};
pub use step::trace_impact;
