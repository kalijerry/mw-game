//! 旗帜与盾牌多层纹章的错误类型、校验辅助与固定布局二进制编解码。

use std::fmt;

use mw_payload::{PayloadError, MAX_BYTES};

use crate::armor_dye::StandardDye;
use crate::banner_crest::{
    BannerCrest, CrestLayer, CrestPattern, BANNER_CREST_VERSION, MAX_CREST_LABEL_BYTES,
    MAX_CREST_LAYERS,
};

pub(crate) const TAG_BANNER: u8 = b'B';
pub(crate) const TAG_SHIELD: u8 = b'S';
const FLAG_NO_LABEL: u8 = 0;
const FLAG_HAS_LABEL: u8 = 1;

/// 纹章载荷校验与编解码错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrestError {
    /// 图案层数超过 [`MAX_CREST_LAYERS`] 上限。
    LayerLimitExceeded(usize),
    /// 可选名称为空（去空白后）或超过 [`MAX_CREST_LABEL_BYTES`]。
    InvalidLabel,
    /// 盾牌已印有纹章，拒绝直接覆盖。
    AlreadyDecorated,
    /// 载荷域名与目标类型不匹配。
    InvalidDomain,
    /// 载荷类型标记字节不匹配。
    InvalidTag(u8),
    /// 不支持的编码版本号。
    InvalidVersion(u8),
    /// 非法染料颜色编号。
    InvalidColor(u8),
    /// 非法花纹模板编号。
    InvalidPattern(u8),
    /// 非法名称存在标志字节。
    InvalidFlag(u8),
    /// 字节流不完整（截断）。
    Truncated,
    /// 字节流尾部包含多余字节。
    TrailingBytes,
    /// 名称字节不是合法 UTF-8。
    CorruptUtf8,
    /// 字节长度超过 [`MAX_BYTES`] 上限。
    TooLarge(usize),
}

impl fmt::Display for CrestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LayerLimitExceeded(n) => {
                write!(f, "纹章图案层数 {n} 超过上限 {MAX_CREST_LAYERS}")
            }
            Self::InvalidLabel => f.write_str("纹章名称为空或超过长度上限"),
            Self::AlreadyDecorated => f.write_str("盾牌已有纹章，不能直接覆盖"),
            Self::InvalidDomain => f.write_str("纹章载荷域名不匹配"),
            Self::InvalidTag(t) => write!(f, "非法纹章类型标记 {t:#x}"),
            Self::InvalidVersion(v) => write!(f, "不支持的纹章编码版本 {v}"),
            Self::InvalidColor(c) => write!(f, "非法染料颜色编号 {c}"),
            Self::InvalidPattern(p) => write!(f, "非法花纹模板编号 {p}"),
            Self::InvalidFlag(flag) => write!(f, "非法纹章标志字节 {flag}"),
            Self::Truncated => f.write_str("纹章字节流不完整"),
            Self::TrailingBytes => f.write_str("纹章字节流存在多余尾随字节"),
            Self::CorruptUtf8 => f.write_str("纹章名称不是合法 UTF-8"),
            Self::TooLarge(n) => write!(f, "纹章载荷 {n} 字节超过上限 {MAX_BYTES}"),
        }
    }
}

impl std::error::Error for CrestError {}

impl From<PayloadError> for CrestError {
    fn from(err: PayloadError) -> Self {
        match err {
            PayloadError::Truncated => Self::Truncated,
            PayloadError::UnknownVersion(v) => Self::InvalidVersion(v),
            PayloadError::TooLarge(n) => Self::TooLarge(n),
            PayloadError::Invalid(_) => Self::InvalidDomain,
        }
    }
}

pub(crate) fn color_to_id(color: StandardDye) -> u8 {
    StandardDye::ALL
        .iter()
        .position(|&c| c == color)
        .expect("every StandardDye is in StandardDye::ALL") as u8
}

pub(crate) fn color_from_id(id: u8) -> Result<StandardDye, CrestError> {
    StandardDye::ALL
        .get(id as usize)
        .copied()
        .ok_or(CrestError::InvalidColor(id))
}

pub(crate) fn clean_label(raw: Option<&str>) -> Result<Option<String>, CrestError> {
    match raw {
        None => Ok(None),
        Some(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.len() > MAX_CREST_LABEL_BYTES {
                return Err(CrestError::InvalidLabel);
            }
            Ok(Some(trimmed.to_owned()))
        }
    }
}

pub(crate) fn encode_with_tag(tag: u8, crest: &BannerCrest) -> Vec<u8> {
    let label_extra = crest.label().map_or(0, |s| 1 + s.len());
    let mut out = Vec::with_capacity(5 + crest.layers().len() * 2 + label_extra);
    out.push(tag);
    out.push(BANNER_CREST_VERSION);
    out.push(color_to_id(crest.base()));
    out.push(crest.layers().len() as u8);
    for layer in crest.layers() {
        out.push(layer.pattern.id());
        out.push(color_to_id(layer.color));
    }
    match crest.label() {
        None => out.push(FLAG_NO_LABEL),
        Some(text) => {
            out.push(FLAG_HAS_LABEL);
            out.push(text.len() as u8);
            out.extend_from_slice(text.as_bytes());
        }
    }
    out
}

pub(crate) fn decode_with_tag(expected_tag: u8, bytes: &[u8]) -> Result<BannerCrest, CrestError> {
    if bytes.len() < 4 {
        return Err(CrestError::Truncated);
    }
    if bytes[0] != expected_tag {
        return Err(CrestError::InvalidTag(bytes[0]));
    }
    if bytes[1] != BANNER_CREST_VERSION {
        return Err(CrestError::InvalidVersion(bytes[1]));
    }
    let base = color_from_id(bytes[2])?;
    let count = bytes[3] as usize;
    if count > MAX_CREST_LAYERS {
        return Err(CrestError::LayerLimitExceeded(count));
    }
    let mut cursor = 4 + count * 2;
    if bytes.len() <= cursor {
        return Err(CrestError::Truncated);
    }
    let mut layers = Vec::with_capacity(count);
    for i in 0..count {
        let pat_id = bytes[4 + i * 2];
        let pattern = CrestPattern::from_id(pat_id).ok_or(CrestError::InvalidPattern(pat_id))?;
        let color = color_from_id(bytes[4 + i * 2 + 1])?;
        layers.push(CrestLayer { pattern, color });
    }
    let flag = bytes[cursor];
    cursor += 1;
    let label = match flag {
        FLAG_NO_LABEL => None,
        FLAG_HAS_LABEL => {
            if cursor >= bytes.len() {
                return Err(CrestError::Truncated);
            }
            let len = bytes[cursor] as usize;
            cursor += 1;
            let end = cursor.checked_add(len).ok_or(CrestError::Truncated)?;
            if bytes.len() < end {
                return Err(CrestError::Truncated);
            }
            let raw =
                std::str::from_utf8(&bytes[cursor..end]).map_err(|_| CrestError::CorruptUtf8)?;
            cursor = end;
            clean_label(Some(raw))?
        }
        other => return Err(CrestError::InvalidFlag(other)),
    };
    if cursor != bytes.len() {
        return Err(CrestError::TrailingBytes);
    }
    BannerCrest::from_parts(base, layers, label.as_deref())
}
