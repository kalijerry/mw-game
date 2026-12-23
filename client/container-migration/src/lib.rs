//! 容器旧档迁移与编解码：冻结的历史物品编号表、箱子与熔炉共用的稳定物品键编解码、
//! 以及在存档锁内协同推进 `chests` 与 `furnaces` 两个域的事务迁移流程。
//!
//! 本包只依赖数据与存档基础设施（`mw-items`、`mw-migrate`、`mw-runtime`、`mw-sandbox`、
//! `mw-save`、`mw-world`），不依赖 `mw-play`、图形或窗口框架。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod codec;
pub mod legacy;
mod migration;
mod target;

pub use legacy::{chests_v1_to_v2, Legacy, CHESTS_V1_SLOTS};
pub use migration::{load, read};
pub use target::{migrate_report_notices, ContainerTarget, MigrationNotice};
