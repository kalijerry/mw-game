//! 联机消息格式与版本追踪。
//!
//! Bounded, canonical messages. Revision tracking is independent of local chunk edits.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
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
mod wardrobe;
pub use armor::{ArmorList, ARMOR_EXT_TAG, ARMOR_SLOT_COUNT};
pub use dig::{DigList, DigMark, DIG_EXT_TAG, MAX_DIG_STAGE};
pub use held::HeldList;
pub use locator::{LocatorState, LOCATOR_EXT_TAG};
pub use wardrobe::{
    is_builtin_outfit_id, valid_wardrobe_id, valid_wardrobe_version, OutfitRef, WardrobeChoice,
    WardrobeEvent, WardrobeSnapshot, BUILTIN_PACK, BUILTIN_VERSION, MAX_WARDROBE_EVENT_BYTES,
    MAX_WARDROBE_ID_LEN, MAX_WARDROBE_REQ_BYTES, MAX_WARDROBE_VERSION_LEN, WARDROBE_EXT_TAG,
    WARDROBE_VERSION,
};
mod pull;
pub use pull::{Pull, PullRule};
pub use receiver::*;
pub use spectacle::*;
pub use table::*;

/// 联机消息编解码、线框校验与名称表同步错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    /// 输入字节过短或声明长度超出实际内容。
    Truncated,
    /// 线框魔数不是 `b"MW"`。
    BadMagic,
    /// 线框协议版本不受支持，附对端版本号。
    BadVersion(u16),
    /// 未知的线框消息类型标签，附原始标签值。
    BadKind(u8),
    /// 帧长或条目数超过协议上限，附实际大小。
    TooLarge(usize),
    /// 线框 CRC32 校验失败或长度字段损坏。
    BadCrc,
    /// 变长整数编码非法、溢出或坐标越界。
    BadVarint,
    /// 调色板、名称表条目或方块槽位越界或非法。
    BadPalette,
    /// 修订号未递增、游程越界或扩展字段取值非法。
    BadRun,
    /// 名称表追加起点与本机当前长度不连续。
    TableGap {
        /// 本机已同步的名称表长度。
        have: u32,
        /// 更新载荷声明的起始长度。
        base: u32,
    },
    /// 区块里真的用到了本机没有的方块，附对端编号。名称表里有而没用到的不算。
    UnknownBlock(u32),
}
