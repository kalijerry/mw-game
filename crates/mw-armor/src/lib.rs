//! 载具各向异性方向装甲纯规则库。
//!
//! 承接总览 #3547 §6：
//! - 仅服务于模块化动态载具（默认单车至多 131072 格），不面向静态世界地形或建筑。
//! - 蓝图/拓扑输入与运行期损伤状态分离；损伤仅存在稀疏侧车 [`ArmorState`] 中。
//! - 拓扑编译器自动识别正交 `0°/90°` 交叉叠层与相交板材接触面并生成 [`CrossPlyAnchor`]
//!   与有效屈曲跨距 `L_eff`，不强制要求额外专用肋骨方块。
//! - 数值计算使用受限 IEEE-754 基础浮点（`+ - * / sqrt min max`）与规范序 `Vec` / `BTreeMap`。
//! - 无 `serde`、`rapier3d`、`mw-world`、`mw-runtime`、墙钟或自建线程依赖。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod ballistics;
pub mod buckling;
pub mod codec;
pub mod config;
pub mod delta;
pub mod dent;
pub mod fracture;
pub mod propagate;
pub mod repair;
pub mod seam;
pub mod shell;
pub mod solver;
mod solver_passes;
pub mod state;
mod state_ops;
pub mod topology;
mod topology_anchors;
pub mod types;
pub mod unzip;

pub use config::{ArmorBudgetConfig, ArmorTuning, DEFAULT_CELL_SIZE, MAX_VEHICLE_CELLS};
pub use state::{ArmorState, CellDamage};
pub use topology::{compile_topology, ArmorTopology};
pub use types::{
    AnchorId, AnchorKind, ArmorError, ArmorEvent, CellInput, CrossPlyAnchor, LocalCell, SeamEdge,
    SeamId, StripAxis, StripId, StripInfo,
};
