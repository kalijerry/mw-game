//! 地下流体田：每块田的种类、初始储量和基础产率，产率随储量衰减，停抽后缓慢恢复。
//!
//! 规则见 `docs/design/world/underground-fluids.md`。本包主要包含以下部分：
//! - [`Field`] 和 [`FieldMap`]：一块田是什么、哪里有田。田的位置和数值由世界生成器
//!   （`mw-worldgen`）按种子给出，实现 [`FieldMap`]；本包不认识生成器。
//! - [`Ledger`]：各块田当前的储量。抽取设备每个周期调用一次 [`Ledger::draw`]，
//!   拿到这一周期的产量；游戏每帧用 [`Ledger::advance`] 推进时间，停抽的田按规则恢复。
//! - [`LedgerSave`]：把储量存进 `mw-save` 的状态存档。
//! - [`reservoir`]：藏深与压力、钻井泥浆和钻头、增产办法和井距的纯规则。
//! - [`gathering`]：集油站、注水站和泵站的布局规则。
//! - [`world_underground_fluids`]：抽取机档位、设备编号簿、按编号结算与读数仪。
//!
//! 全部整数运算，结果只由调用顺序决定。流体用名称（如 `crude_oil`）标识，
//! 由抽取设备一侧换成自己的流体编号。
//!
//! # 边界
//!
//! 只依赖 `mw-save`（只用它的 `Persist` 与字节读写器）。抽取设备（`mw-machine`、
//! `mw-content`）不依赖本包也能工作：会话层把 [`Ledger::draw`] 的结果当作泵的产出。
#![warn(missing_docs)]

mod field;
pub mod gathering;
mod ledger;
mod persist;
pub mod reservoir;
pub mod world_underground_fluids;

pub use field::{cycle, Cycle, Field, FieldId, FieldMap, CYCLE_MS, FLOOR_PERCENT, RECOVER_MS};
pub use ledger::Ledger;
pub use persist::{LedgerSave, DOMAIN};
