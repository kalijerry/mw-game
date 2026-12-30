//! 连锁挖掘与形状掘进配置的校验与编解码错误类型。

use std::fmt;

/// 配置校验与编解码错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// 魔数与预期不符。
    BadMagic,
    /// 不支持的配置格式版本。
    UnsupportedVersion(u8),
    /// 字节长度不足，数据被截断。
    Truncated,
    /// 末尾存在未消费的多余字节。
    TrailingBytes(usize),
    /// 标志位包含未知保留位。
    UnknownFlags(u8),
    /// 无效的形状掘进模式编码值。
    InvalidShapeMode(u8),
    /// 无效的邻接方式编码值。
    InvalidAdjacency(u8),
    /// 单次最大挖掘格数超出允许范围。
    InvalidMaxBlocks(u16),
    /// 低耐久保留阈值超出允许范围。
    InvalidReserve(u32),
    /// 阶梯下挖步数超出允许范围。
    InvalidStairSteps(u8),
    /// 防误挖白名单条目数超出上限。
    TooManyAllowlistEntries(usize),
    /// 白名单中的方块标识不合法。
    InvalidBlockId(String),
    /// 白名单未按严格字典序递增排列或存在重复项。
    AllowlistNotCanonical,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => f.write_str("invalid config magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported config version: {v}"),
            Self::Truncated => f.write_str("truncated config bytes"),
            Self::TrailingBytes(n) => write!(f, "unexpected trailing bytes: {n}"),
            Self::UnknownFlags(bits) => write!(f, "unknown config flag bits: {bits:#04x}"),
            Self::InvalidShapeMode(v) => write!(f, "invalid shape mode tag: {v}"),
            Self::InvalidAdjacency(v) => write!(f, "invalid adjacency tag: {v}"),
            Self::InvalidMaxBlocks(v) => write!(f, "max_blocks out of range: {v}"),
            Self::InvalidReserve(v) => write!(f, "min_durability_reserve out of range: {v}"),
            Self::InvalidStairSteps(v) => write!(f, "stair_steps out of range: {v}"),
            Self::TooManyAllowlistEntries(n) => write!(f, "too many allowlist entries: {n}"),
            Self::InvalidBlockId(id) => write!(f, "invalid block id: {id}"),
            Self::AllowlistNotCanonical => {
                f.write_str("allowlist must be strictly sorted and unique")
            }
        }
    }
}

impl std::error::Error for ConfigError {}
