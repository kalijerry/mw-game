//! 图鉴发现进度与共用校验的确定性编解码。
//!
//! 为资源作物与产材蜜蜂图鉴提供零额外依赖的规范二进制格式，
//! 严格校验魔数、版本、条目顺序与标识字符，避免存档或联机同步时
//! 出现静默截断或非确定性序列化。

use crate::{Dec, Enc, Window};
use std::collections::BTreeMap;
use std::fmt;

/// 图鉴发现进度二进制魔数。
pub const ATLAS_PROGRESS_MAGIC: [u8; 4] = *b"MWAP";

/// 图鉴发现进度格式版本。
pub const ATLAS_PROGRESS_VERSION: u8 = 1;

/// 单份图鉴进度允许的最大物种条目数。
pub const MAX_CATALOG_ENTRIES: usize = 4096;

/// 物种或方块 ID 的最大 UTF-8 字节长度。
pub const MAX_ID_BYTES: usize = 128;

/// 图鉴类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum CatalogKind {
    /// 资源作物图鉴。
    Crop = 1,
    /// 产材蜜蜂图鉴。
    Bee = 2,
}

impl CatalogKind {
    fn from_u8(v: u8) -> Result<Self, AtlasCodecError> {
        match v {
            1 => Ok(Self::Crop),
            2 => Ok(Self::Bee),
            _ => Err(AtlasCodecError::UnknownCatalogKind(v)),
        }
    }
}

/// 单个物种的发现阶段，只允许单调递增。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum DiscoveryState {
    /// 已目击或查阅过物种。
    Seen = 1,
    /// 已通过育种/杂交获得。
    Bred = 2,
    /// 已成功收获或提取产物。
    Harvested = 3,
}

impl DiscoveryState {
    fn from_u8(v: u8) -> Result<Self, AtlasCodecError> {
        match v {
            1 => Ok(Self::Seen),
            2 => Ok(Self::Bred),
            3 => Ok(Self::Harvested),
            _ => Err(AtlasCodecError::UnknownDiscoveryState(v)),
        }
    }
}

/// 图鉴进度与育种提示编解码/校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtlasCodecError {
    /// 二进制魔数不匹配。
    BadMagic,
    /// 不支持的格式版本。
    UnknownVersion(u8),
    /// 未知图鉴类别字节。
    UnknownCatalogKind(u8),
    /// 未知发现阶段字节。
    UnknownDiscoveryState(u8),
    /// 非法布尔/标签字节。
    InvalidTag(u8),
    /// ID 为空、过长或包含控制字符。
    InvalidId(String),
    /// 条目数超过上限。
    TooManyEntries(usize),
    /// 解码流中存在未按字典序升序排列或重复的 ID。
    UnsortedOrDuplicateId(String),
    /// 合并时图鉴类别不一致。
    KindMismatch {
        /// 目标图鉴类别。
        expected: CatalogKind,
        /// 来源图鉴类别。
        actual: CatalogKind,
    },
    /// 温湿度窗口参数越界。
    InvalidWindow(Window),
    /// 开花方块与半径组合不自洽。
    InvalidBloomCondition {
        /// 方块 ID（若有）。
        block: Option<String>,
        /// 检测半径。
        radius: u8,
    },
    /// 底层二进制读取错误（截断、非法 UTF-8、尾部多余字节等）。
    Wire(String),
}

impl fmt::Display for AtlasCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "bad magic bytes"),
            Self::UnknownVersion(v) => write!(f, "unknown format version: {v}"),
            Self::UnknownCatalogKind(v) => write!(f, "unknown catalog kind: {v}"),
            Self::UnknownDiscoveryState(v) => write!(f, "unknown discovery state: {v}"),
            Self::InvalidTag(v) => write!(f, "invalid flag tag: {v}"),
            Self::InvalidId(id) => write!(f, "invalid identifier: {id:?}"),
            Self::TooManyEntries(n) => write!(f, "too many catalog entries: {n}"),
            Self::UnsortedOrDuplicateId(id) => {
                write!(f, "unsorted or duplicate catalog id: {id:?}")
            }
            Self::KindMismatch { expected, actual } => {
                write!(
                    f,
                    "catalog kind mismatch: expected {expected:?}, got {actual:?}"
                )
            }
            Self::InvalidWindow(w) => write!(f, "invalid climate window: {w:?}"),
            Self::InvalidBloomCondition { block, radius } => {
                write!(
                    f,
                    "invalid bloom condition: block={block:?}, radius={radius}"
                )
            }
            Self::Wire(msg) => write!(f, "wire error: {msg}"),
        }
    }
}

impl std::error::Error for AtlasCodecError {}

/// 校验物种或方块 ID：非空、不超过 [`MAX_ID_BYTES`] 字节、不含控制字符或首尾空白。
pub fn validate_bio_id(id: &str) -> Result<(), AtlasCodecError> {
    if id.is_empty()
        || id.len() > MAX_ID_BYTES
        || id.trim() != id
        || id.chars().any(char::is_control)
    {
        return Err(AtlasCodecError::InvalidId(id.to_owned()));
    }
    Ok(())
}

/// 某类图鉴的发现进度表，内部使用 `BTreeMap` 保证确定性顺序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogProgress {
    /// 图鉴类别。
    pub kind: CatalogKind,
    /// 物种 ID 到发现阶段的有序映射。
    pub entries: BTreeMap<String, DiscoveryState>,
}

impl CatalogProgress {
    /// 创建空的图鉴发现进度。
    pub fn new(kind: CatalogKind) -> Self {
        Self {
            kind,
            entries: BTreeMap::new(),
        }
    }

    /// 记录物种发现阶段；只允许单调升级，不发生回退。
    /// 返回 `Ok(true)` 表示条目新增或阶段提升。
    pub fn record(
        &mut self,
        species_id: &str,
        state: DiscoveryState,
    ) -> Result<bool, AtlasCodecError> {
        validate_bio_id(species_id)?;
        if let Some(existing) = self.entries.get_mut(species_id) {
            if state > *existing {
                *existing = state;
                return Ok(true);
            }
            return Ok(false);
        }
        if self.entries.len() >= MAX_CATALOG_ENTRIES {
            return Err(AtlasCodecError::TooManyEntries(self.entries.len() + 1));
        }
        self.entries.insert(species_id.to_owned(), state);
        Ok(true)
    }

    /// 查询物种当前的发现阶段。
    pub fn state_of(&self, species_id: &str) -> Option<DiscoveryState> {
        self.entries.get(species_id).copied()
    }

    /// 返回 `(已目击及以上, 已育种及以上, 已收获)` 累计数量。
    pub fn counts(&self) -> (usize, usize, usize) {
        let mut seen = 0;
        let mut bred = 0;
        let mut harvested = 0;
        for state in self.entries.values() {
            seen += 1;
            if *state >= DiscoveryState::Bred {
                bred += 1;
            }
            if *state >= DiscoveryState::Harvested {
                harvested += 1;
            }
        }
        (seen, bred, harvested)
    }

    /// 按单调并集规则合并另一份同类别进度，返回实际新增或升级的条目数。
    pub fn merge_from(&mut self, other: &Self) -> Result<usize, AtlasCodecError> {
        if self.kind != other.kind {
            return Err(AtlasCodecError::KindMismatch {
                expected: self.kind,
                actual: other.kind,
            });
        }
        other.validate()?;
        let mut changed = 0;
        for (id, state) in &other.entries {
            if self.record(id, *state)? {
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// 校验当前进度表的条目数上限及全部 ID。
    pub fn validate(&self) -> Result<(), AtlasCodecError> {
        if self.entries.len() > MAX_CATALOG_ENTRIES {
            return Err(AtlasCodecError::TooManyEntries(self.entries.len()));
        }
        for id in self.entries.keys() {
            validate_bio_id(id)?;
        }
        Ok(())
    }
}

/// 将图鉴发现进度编码为规范、确定性的二进制字节流。
pub fn encode_catalog_progress(progress: &CatalogProgress) -> Result<Vec<u8>, AtlasCodecError> {
    progress.validate()?;
    let mut enc = Enc::new();
    for b in ATLAS_PROGRESS_MAGIC {
        enc.u8(b);
    }
    enc.u8(ATLAS_PROGRESS_VERSION)
        .u8(progress.kind as u8)
        .u32(u32::try_from(progress.entries.len()).unwrap_or(u32::MAX));
    for (id, state) in &progress.entries {
        enc.str(id).u8(*state as u8);
    }
    Ok(enc.finish())
}

/// 从二进制字节流解码图鉴发现进度，并严格校验规范升序与尾部边界。
pub fn decode_catalog_progress(bytes: &[u8]) -> Result<CatalogProgress, AtlasCodecError> {
    let mut dec = Dec::new(bytes);
    let magic = [
        dec.u8().map_err(AtlasCodecError::Wire)?,
        dec.u8().map_err(AtlasCodecError::Wire)?,
        dec.u8().map_err(AtlasCodecError::Wire)?,
        dec.u8().map_err(AtlasCodecError::Wire)?,
    ];
    if magic != ATLAS_PROGRESS_MAGIC {
        return Err(AtlasCodecError::BadMagic);
    }
    let version = dec.u8().map_err(AtlasCodecError::Wire)?;
    if version != ATLAS_PROGRESS_VERSION {
        return Err(AtlasCodecError::UnknownVersion(version));
    }
    let kind = CatalogKind::from_u8(dec.u8().map_err(AtlasCodecError::Wire)?)?;
    let count = dec.u32().map_err(AtlasCodecError::Wire)? as usize;
    if count > MAX_CATALOG_ENTRIES {
        return Err(AtlasCodecError::TooManyEntries(count));
    }
    let mut entries = BTreeMap::new();
    let mut prev: Option<String> = None;
    for _ in 0..count {
        let id = dec.str().map_err(AtlasCodecError::Wire)?;
        validate_bio_id(id)?;
        if let Some(prev_id) = &prev {
            if id <= prev_id.as_str() {
                return Err(AtlasCodecError::UnsortedOrDuplicateId(id.to_owned()));
            }
        }
        let state = DiscoveryState::from_u8(dec.u8().map_err(AtlasCodecError::Wire)?)?;
        prev = Some(id.to_owned());
        entries.insert(id.to_owned(), state);
    }
    dec.finish().map_err(AtlasCodecError::Wire)?;
    Ok(CatalogProgress { kind, entries })
}
