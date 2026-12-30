//! 纯底座建筑互动装饰存档编解码：置物架、雕纹书架、讲台与展示陈列件。
//!
//! 采用确定性小端二进制格式，零外部依赖，自带魔数、版本号与边界校验；
//! 锚点记录统一使用 64 位 [`crate::decor_props::CellCoord`]（`mw_world::Coord`）。

mod display;
mod snapshot;
mod storage;
mod wire;

use std::fmt;

use crate::decor_display::DisplayError;
use crate::decor_storage::DecorStorageError;

pub use display::{
    decode_armor_stand, decode_decorated_pot, decode_display_frame, decode_flower_pot,
    encode_armor_stand, encode_decorated_pot, encode_display_frame, encode_flower_pot,
};
pub use snapshot::{decode_anchored_snapshot, encode_anchored_snapshot, DecorSnapshot};
pub use storage::{
    decode_carved_bookcase, decode_display_shelf, decode_reading_lectern, encode_carved_bookcase,
    encode_display_shelf, encode_reading_lectern,
};

/// 存档编码魔数（8 字节）。
pub const DECOR_PERSIST_MAGIC: &[u8; 8] = b"MWDECOR1";
/// 当前存档格式版本号。
pub const DECOR_PERSIST_VERSION: u8 = 1;
/// 单个字符串字段允许的最大字节长度（防止畸形输入触发超大分配）。
pub const MAX_DECOR_STR_BYTES: usize = 512;

/// 建筑互动装饰存档编解码与恢复校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecorPersistError {
    /// 魔数头不匹配。
    BadHeader,
    /// 版本号不受支持。
    UnsupportedVersion(u8),
    /// 记录类型标签不匹配或未知。
    InvalidTag(&'static str, u8),
    /// 输入字节提前结束。
    UnexpectedEof,
    /// 合法记录末尾存在多余字节。
    TrailingBytes(usize),
    /// 字符串字段不是合法 UTF-8。
    InvalidUtf8,
    /// 字符串字节长度超出上限。
    StringTooLong {
        /// 实际字节长度。
        got: usize,
        /// 允许的最大字节长度。
        max: usize,
    },
    /// 布尔标志不是 `0` 或 `1`。
    InvalidBool(u8),
    /// 物品或书籍键名为空。
    EmptyItemKey,
    /// 数量或计数越界。
    InvalidCount {
        /// 字段名。
        field: &'static str,
        /// 实际值。
        got: usize,
        /// 允许上限。
        max: usize,
    },
    /// 物品展示框旋转档位非法或空框带非零旋转。
    InvalidRotation(u8),
    /// 恢复存储结构状态时校验失败。
    Storage(DecorStorageError),
    /// 恢复展示结构状态时校验失败。
    Display(DisplayError),
}

impl fmt::Display for DecorPersistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadHeader => write!(f, "decor persist magic mismatch"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported decor persist version {v}"),
            Self::InvalidTag(kind, tag) => write!(f, "invalid {kind} tag {tag}"),
            Self::UnexpectedEof => write!(f, "unexpected end of decor persist bytes"),
            Self::TrailingBytes(n) => write!(f, "unexpected {n} trailing bytes"),
            Self::InvalidUtf8 => write!(f, "invalid utf-8 in decor persist string"),
            Self::StringTooLong { got, max } => {
                write!(f, "decor string too long: {got} > {max}")
            }
            Self::InvalidBool(v) => write!(f, "invalid bool byte {v}"),
            Self::EmptyItemKey => write!(f, "decor item key must not be empty"),
            Self::InvalidCount { field, got, max } => {
                write!(f, "invalid {field} count {got} (max {max})")
            }
            Self::InvalidRotation(r) => write!(f, "invalid display frame rotation {r}"),
            Self::Storage(err) => write!(f, "decor storage validation failed: {err:?}"),
            Self::Display(err) => write!(f, "decor display validation failed: {err:?}"),
        }
    }
}

impl std::error::Error for DecorPersistError {}

impl From<DecorStorageError> for DecorPersistError {
    fn from(err: DecorStorageError) -> Self {
        Self::Storage(err)
    }
}

impl From<DisplayError> for DecorPersistError {
    fn from(err: DisplayError) -> Self {
        Self::Display(err)
    }
}
