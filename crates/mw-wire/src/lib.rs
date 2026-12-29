//! 联机消息格式与版本追踪。
//!
//! Bounded, canonical messages. Revision tracking is independent of local chunk edits.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod actor_down;
mod actor_hurt;
mod actors;
mod actors_codec;
mod actors_undo;
mod bobber;
mod chunks;
mod codec;
mod drops;
mod entities;
mod environment;
mod frame;
mod items;
mod path;
mod presence;
mod receiver;
mod spectacle;
mod table;
pub use actor_down::*;
pub use actor_hurt::*;
pub use actors::*;
pub use actors_codec::*;
pub use actors_undo::ActorUndoLog;
pub use bobber::*;
pub use chunks::*;
pub use drops::*;
pub use entities::*;
pub use environment::*;
pub use frame::*;
pub use items::*;
pub use path::*;
pub use presence::*;
mod armor;
mod dig;
mod held;
mod locator;
pub use armor::{ArmorList, ARMOR_EXT_TAG, ARMOR_SLOT_COUNT};
pub use dig::{DigList, DigMark, DIG_EXT_TAG, MAX_DIG_STAGE};
pub use held::HeldList;
pub use locator::{LocatorState, LOCATOR_EXT_TAG};
mod pull;
pub use pull::{Pull, PullRule};
pub use receiver::*;
pub use spectacle::*;
pub use table::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    Truncated,
    BadMagic,
    BadVersion(u16),
    BadKind(u8),
    TooLarge(usize),
    BadCrc,
    BadVarint,
    BadPalette,
    BadRun,
    TableGap {
        have: u32,
        base: u32,
    },
    /// 区块里真的用到了本机没有的方块，附对端编号。名称表里有而没用到的不算。
    UnknownBlock(u32),
}
