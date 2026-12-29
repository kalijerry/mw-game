//! 纯底座便携储物与跨维个人箱共用常量、颜色表、防套娃判定与字节数据编解码。

use std::collections::BTreeMap;
use std::fmt;

use mw_payload::{PayloadError, Reader, Writer, MAX_BYTES};

/// 16 种标准便携储物配色（收纳袋与便携折叠储物箱共用）。
pub const STORAGE_COLORS: [&str; 16] = [
    "white",
    "light_gray",
    "gray",
    "black",
    "brown",
    "red",
    "orange",
    "yellow",
    "lime",
    "green",
    "cyan",
    "light_blue",
    "blue",
    "purple",
    "magenta",
    "pink",
];

/// 收纳袋载荷域名（写入 `payload.bundle`）。
pub const BUNDLE_DOMAIN: &str = "bundle";
/// 便携折叠储物箱载荷域名（写入 `payload.portable_box`）。
pub const PORTABLE_BOX_DOMAIN: &str = "portable_box";
/// 便携折叠储物箱格数。
pub const PORTABLE_BOX_SLOTS: usize = 27;
/// 跨维个人绑定储物箱格数。
pub const BOUND_CHEST_SLOTS: usize = 27;
/// 收纳袋最大总权重（不可堆叠 64、16 堆叠 4、64 堆叠 1）。
pub const BUNDLE_MAX_WEIGHT: u32 = 64;
/// 便携储物载荷当前编码版本。
pub const STORAGE_PAYLOAD_VERSION: u8 = 1;

/// 便携储物编解码与规则校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// 物品键为空或不符合规定。
    InvalidKey,
    /// 禁止套娃放入收纳袋或便携储物箱。
    NestingForbidden,
    /// 超出收纳袋总权重上限。
    WeightExceeded,
    /// 槽位下标超出容量范围。
    SlotOutOfRange,
    /// 槽位下标重复或乱序。
    DuplicateSlot,
    /// 物品数量为 0 或非法。
    InvalidCount,
    /// 附加数据键重复、乱序或格式错误。
    InvalidData,
    /// 载荷版本高于当前支持版本。
    UnknownVersion(u8),
    /// 载荷字节不完整或含有多余尾字节。
    Truncated,
    /// 载荷字节数超过上限。
    TooLarge(usize),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey => f.write_str("物品键无效"),
            Self::NestingForbidden => f.write_str("禁止将便携储物道具嵌套放入内部"),
            Self::WeightExceeded => f.write_str("超出收纳袋容量上限"),
            Self::SlotOutOfRange => f.write_str("槽位序号超出范围"),
            Self::DuplicateSlot => f.write_str("槽位序号重复或乱序"),
            Self::InvalidCount => f.write_str("物品数量无效"),
            Self::InvalidData => f.write_str("物品附加数据无效"),
            Self::UnknownVersion(v) => write!(f, "不支持的储物载荷版本 {v}"),
            Self::Truncated => f.write_str("储物载荷不完整或有多余字节"),
            Self::TooLarge(n) => write!(f, "储物载荷 {n} 字节超过上限 {MAX_BYTES}"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<PayloadError> for StorageError {
    fn from(err: PayloadError) -> Self {
        match err {
            PayloadError::Truncated => Self::Truncated,
            PayloadError::UnknownVersion(v) => Self::UnknownVersion(v),
            PayloadError::TooLarge(n) => Self::TooLarge(n),
            PayloadError::Invalid(_) => Self::InvalidData,
        }
    }
}

/// 剥离可选 `base:` 命名空间前缀，便于物品键与方块名共用匹配逻辑。
pub(crate) fn bare_key(name: &str) -> &str {
    name.strip_prefix("base:").unwrap_or(name)
}

/// 判断物品键或方块名是否属于收纳袋（含无色默认款与 16 色变体）。
pub fn is_bundle_key(key: &str) -> bool {
    let bare = bare_key(key);
    bare == "bundle"
        || bare
            .strip_prefix("bundle_")
            .is_some_and(|c| STORAGE_COLORS.contains(&c))
}

/// 判断物品键或方块名是否属于便携折叠储物箱（含无色默认款与 16 色变体）。
pub fn is_portable_box_key(key: &str) -> bool {
    let bare = bare_key(key);
    bare == "portable_box"
        || bare
            .strip_prefix("portable_box_")
            .is_some_and(|c| STORAGE_COLORS.contains(&c))
}

/// 判断物品键或方块名是否为跨维个人绑定储物箱。
pub fn is_bound_chest_key(key: &str) -> bool {
    bare_key(key) == "bound_chest"
}

/// 解析收纳袋或便携箱键名上的颜色后缀；无色款或无关键返回 `None`。
pub fn storage_color(key: &str) -> Option<&'static str> {
    let bare = bare_key(key);
    let suffix = bare
        .strip_prefix("bundle_")
        .or_else(|| bare.strip_prefix("portable_box_"))?;
    STORAGE_COLORS.iter().copied().find(|&c| c == suffix)
}

/// 将便携箱物品键转为对应方块稳定名（`base:portable_box[_<color>]`）。
pub fn portable_box_block(key: &str) -> Option<String> {
    if !is_portable_box_key(key) {
        return None;
    }
    Some(format!("base:{}", bare_key(key)))
}

/// 将便携箱方块名转为对应物品键（`portable_box[_<color>]`）。
pub fn item_for_portable_box_block(block: &str) -> Option<String> {
    if !is_portable_box_key(block) {
        return None;
    }
    Some(bare_key(block).to_owned())
}

/// 计算单件物品占用的收纳袋权重（按基础堆叠上限计算，不受增容核倍数影响）。
///
/// 不可堆叠（上限 1）计 64，16 堆叠计 4，64 堆叠计 1；其余值向上取整。
pub const fn bundle_item_weight(base_max_stack: u32) -> u32 {
    if base_max_stack <= 1 {
        BUNDLE_MAX_WEIGHT
    } else {
        BUNDLE_MAX_WEIGHT.div_ceil(base_max_stack)
    }
}

pub(crate) fn write_data_map(
    w: &mut Writer,
    data: &BTreeMap<String, Vec<u8>>,
) -> Result<(), StorageError> {
    w.u32(data.len() as u32);
    for (k, v) in data {
        if k.is_empty() || k.len() > u16::MAX as usize {
            return Err(StorageError::InvalidData);
        }
        w.str(k).u32(v.len() as u32);
        for &b in v {
            w.u8(b);
        }
    }
    Ok(())
}

pub(crate) fn read_data_map(r: &mut Reader<'_>) -> Result<BTreeMap<String, Vec<u8>>, StorageError> {
    let n = r.u32()? as usize;
    if n > MAX_BYTES / 8 {
        return Err(StorageError::InvalidData);
    }
    let mut map = BTreeMap::new();
    for _ in 0..n {
        let k = r.str()?;
        if k.is_empty()
            || map
                .last_key_value()
                .is_some_and(|(last, _): (&String, _)| last.as_str() >= k.as_str())
        {
            return Err(StorageError::InvalidData);
        }
        let len = r.u32()? as usize;
        if len > r.remaining() {
            return Err(StorageError::Truncated);
        }
        let mut v = Vec::with_capacity(len);
        for _ in 0..len {
            v.push(r.u8()?);
        }
        map.insert(k, v);
    }
    Ok(map)
}
