//! 遗迹运行时存档格式常量与编解码错误类型定义。

use std::fmt;

/// 存档魔数（4 字节 ASCII）。
pub const RUINS_PERSIST_MAGIC: [u8; 4] = *b"MWRP";

/// 当前存档格式版本号。
pub const RUINS_PERSIST_VERSION: u16 = 1;

/// 单类记录条数上限，防止损坏数据触发大内存分配。
pub const MAX_PERSIST_ENTRIES: u32 = 65_536;

/// 单个字符串字节长度上限。
pub const MAX_PERSIST_STRING_BYTES: u32 = 256;

/// 存档编解码与版本校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PersistCodecError {
    /// 文件头魔数不匹配。
    InvalidMagic,
    /// 存档格式版本号不受支持。
    UnsupportedVersion {
        /// 实际读取到的版本号。
        found: u16,
        /// 当前实现期望的版本号。
        expected: u16,
    },
    /// 字节流在读取指定字段时提前结束。
    Truncated {
        /// 被截断的字段名。
        field: &'static str,
    },
    /// 快照末尾存在未消费的多余字节。
    TrailingBytes {
        /// 多余字节数量。
        count: usize,
    },
    /// 枚举或布尔字段出现非法标签值。
    InvalidTag {
        /// 字段名。
        field: &'static str,
        /// 非法标签字节值。
        value: u8,
    },
    /// 字符串字段不是合法 UTF-8。
    InvalidUtf8 {
        /// 字段名。
        field: &'static str,
    },
    /// 字段值违反业务不变量。
    InvalidValue {
        /// 字段名。
        field: &'static str,
    },
    /// 条目数或字符串字节数超出安全上限。
    CountLimitExceeded {
        /// 字段名。
        field: &'static str,
        /// 实际数量。
        count: u32,
        /// 允许的最大数量。
        max: u32,
    },
}

impl fmt::Display for PersistCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "invalid ruins persist magic header"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported ruins persist version {found}, expected {expected}"
                )
            }
            Self::Truncated { field } => write!(f, "truncated field: {field}"),
            Self::TrailingBytes { count } => write!(f, "unexpected {count} trailing bytes"),
            Self::InvalidTag { field, value } => {
                write!(f, "invalid tag {value} for field: {field}")
            }
            Self::InvalidUtf8 { field } => write!(f, "invalid utf-8 in field: {field}"),
            Self::InvalidValue { field } => write!(f, "invalid value in field: {field}"),
            Self::CountLimitExceeded { field, count, max } => {
                write!(f, "count {count} exceeds limit {max} for field: {field}")
            }
        }
    }
}

impl std::error::Error for PersistCodecError {}
