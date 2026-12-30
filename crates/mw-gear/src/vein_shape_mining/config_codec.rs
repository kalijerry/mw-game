//! 连锁挖掘与形状掘进开关、防误挖白名单与耐久保护配置的紧凑二进制编解码与校验。
//!
//! 小端序格式（固定头 16 字节 + 变长白名单）：`magic(4)="MWVM" | version(u8)=1 |
//! flags(u8) | shape_mode(u8) | adjacency(u8) | max_blocks(u16) |
//! min_durability_reserve(u32) | stair_steps(u8) | allowlist_len(u8) | entries...`。
//! `flags`：bit 0 为 `vein_enabled`，bit 1 为 `protect_special`，其余位必须为 0。
//! 每项白名单为 `len(u8, 1..=96) + UTF-8 方块标识`，且严格字典序递增、无重复。

use std::fmt;

use super::{
    Adjacency, MineConfig, ShapeMode, DEFAULT_LOW_DURABILITY_RESERVE, DEFAULT_STAIR_STEPS,
    DEFAULT_VEIN_LIMIT,
};

/// 紧凑配置格式魔数。
pub const CONFIG_MAGIC: [u8; 4] = *b"MWVM";
/// 当前配置格式版本号。
pub const CONFIG_VERSION: u8 = 1;
/// 单次连锁/形状挖掘上限的允许最大值。
pub const MAX_BLOCKS_CAP: u16 = 256;
/// 低耐久保留阈值的允许最大值。
pub const MAX_RESERVE_CAP: u32 = 1024;
/// 阶梯下挖步数的允许最大值。
pub const MAX_STAIR_STEPS_CAP: u8 = 16;
/// 防误挖白名单最大条目数。
pub const MAX_PROTECTED_ALLOWLIST: usize = 64;
/// 单条方块标识最大字节长度。
pub const MAX_BLOCK_ID_LEN: usize = 96;

const HEADER_LEN: usize = 16;
const FLAG_VEIN_ENABLED: u8 = 1 << 0;
const FLAG_PROTECT_SPECIAL: u8 = 1 << 1;
const KNOWN_FLAGS: u8 = FLAG_VEIN_ENABLED | FLAG_PROTECT_SPECIAL;

/// 配置校验与编解码错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    BadMagic,
    UnsupportedVersion(u8),
    Truncated,
    TrailingBytes(usize),
    UnknownFlags(u8),
    InvalidShapeMode(u8),
    InvalidAdjacency(u8),
    InvalidMaxBlocks(u16),
    InvalidReserve(u32),
    InvalidStairSteps(u8),
    TooManyAllowlistEntries(usize),
    InvalidBlockId(String),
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

/// 可持久化的连锁挖掘与形状掘进设置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VeinMiningSettings {
    /// 连锁挖掘热键开关。
    pub vein_enabled: bool,
    /// 当前形状掘进模式。
    pub shape_mode: ShapeMode,
    /// 矿脉/原木连锁邻接方式。
    pub adjacency: Adjacency,
    /// 单次最多挖掘格数（`1..=256`）。
    pub max_blocks: u16,
    /// 低耐久停手保护保留值（`0..=1024`）。
    pub min_durability_reserve: u32,
    /// 是否默认跳过容器、机器本体与玩家标记方块。
    pub protect_special: bool,
    /// 阶梯下挖步数（`1..=16`）。
    pub stair_steps: u8,
    /// 防误挖白名单（规范化为严格字典序递增、无重复）。
    pub protected_allowlist: Vec<String>,
}

impl Default for VeinMiningSettings {
    fn default() -> Self {
        Self {
            vein_enabled: true,
            shape_mode: ShapeMode::Single,
            adjacency: Adjacency::All26,
            max_blocks: DEFAULT_VEIN_LIMIT as u16,
            min_durability_reserve: DEFAULT_LOW_DURABILITY_RESERVE,
            protect_special: true,
            stair_steps: DEFAULT_STAIR_STEPS as u8,
            protected_allowlist: Vec::new(),
        }
    }
}

fn is_valid_block_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_BLOCK_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.:-".contains(&b))
}

fn encode_shape(mode: ShapeMode) -> u8 {
    match mode {
        ShapeMode::Single => 0,
        ShapeMode::Wall3x3 => 1,
        ShapeMode::Tunnel1x2 => 2,
        ShapeMode::StairDown => 3,
    }
}

fn decode_shape(tag: u8) -> Result<ShapeMode, ConfigError> {
    match tag {
        0 => Ok(ShapeMode::Single),
        1 => Ok(ShapeMode::Wall3x3),
        2 => Ok(ShapeMode::Tunnel1x2),
        3 => Ok(ShapeMode::StairDown),
        other => Err(ConfigError::InvalidShapeMode(other)),
    }
}

fn decode_adjacency(tag: u8) -> Result<Adjacency, ConfigError> {
    match tag {
        0 => Ok(Adjacency::Face6),
        1 => Ok(Adjacency::All26),
        other => Err(ConfigError::InvalidAdjacency(other)),
    }
}

impl VeinMiningSettings {
    /// 切换连锁挖掘开关并返回切换后的状态。
    pub fn toggle_vein(&mut self) -> bool {
        self.vein_enabled = !self.vein_enabled;
        self.vein_enabled
    }

    /// 循环切换形状掘进模式（供热键切换使用）。
    pub fn cycle_shape_mode(&mut self) -> ShapeMode {
        self.shape_mode = match self.shape_mode {
            ShapeMode::Single => ShapeMode::Wall3x3,
            ShapeMode::Wall3x3 => ShapeMode::Tunnel1x2,
            ShapeMode::Tunnel1x2 => ShapeMode::StairDown,
            ShapeMode::StairDown => ShapeMode::Single,
        };
        self.shape_mode
    }

    /// 将白名单规范化为严格字典序递增且无重复。
    pub fn normalize_allowlist(&mut self) {
        self.protected_allowlist.sort();
        self.protected_allowlist.dedup();
    }

    /// 判断方块标识是否位于白名单中。
    pub fn is_allowlisted(&self, block_id: &str) -> bool {
        self.protected_allowlist.iter().any(|s| s == block_id)
    }

    /// 转换为规划器使用的 [`MineConfig`]。
    pub fn to_mine_config(
        &self,
        tool_hardness: u8,
        wear_per_block: u32,
        satiety_per_block: u32,
    ) -> MineConfig {
        MineConfig {
            max_blocks: usize::from(self.max_blocks),
            adjacency: self.adjacency,
            wear_per_block,
            satiety_per_block,
            min_durability_reserve: self.min_durability_reserve,
            protect_special: self.protect_special,
            tool_hardness,
        }
    }

    /// 校验全部字段范围与白名单规范性。
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.max_blocks == 0 || self.max_blocks > MAX_BLOCKS_CAP {
            return Err(ConfigError::InvalidMaxBlocks(self.max_blocks));
        }
        if self.min_durability_reserve > MAX_RESERVE_CAP {
            return Err(ConfigError::InvalidReserve(self.min_durability_reserve));
        }
        if self.stair_steps == 0 || self.stair_steps > MAX_STAIR_STEPS_CAP {
            return Err(ConfigError::InvalidStairSteps(self.stair_steps));
        }
        if self.protected_allowlist.len() > MAX_PROTECTED_ALLOWLIST {
            return Err(ConfigError::TooManyAllowlistEntries(
                self.protected_allowlist.len(),
            ));
        }
        for (idx, id) in self.protected_allowlist.iter().enumerate() {
            if !is_valid_block_id(id) {
                return Err(ConfigError::InvalidBlockId(id.clone()));
            }
            if idx > 0 && id <= &self.protected_allowlist[idx - 1] {
                return Err(ConfigError::AllowlistNotCanonical);
            }
        }
        Ok(())
    }

    /// 校验并编码为确定性紧凑字节序列。
    pub fn encode(&self) -> Result<Vec<u8>, ConfigError> {
        self.validate()?;
        let mut out = Vec::with_capacity(HEADER_LEN + self.protected_allowlist.len() * 16);
        let flags = (u8::from(self.vein_enabled) * FLAG_VEIN_ENABLED)
            | (u8::from(self.protect_special) * FLAG_PROTECT_SPECIAL);
        out.extend_from_slice(&CONFIG_MAGIC);
        out.extend_from_slice(&[
            CONFIG_VERSION,
            flags,
            encode_shape(self.shape_mode),
            u8::from(matches!(self.adjacency, Adjacency::All26)),
        ]);
        out.extend_from_slice(&self.max_blocks.to_le_bytes());
        out.extend_from_slice(&self.min_durability_reserve.to_le_bytes());
        out.extend_from_slice(&[self.stair_steps, self.protected_allowlist.len() as u8]);
        for id in &self.protected_allowlist {
            out.push(id.len() as u8);
            out.extend_from_slice(id.as_bytes());
        }
        Ok(out)
    }

    /// 严格解码并校验紧凑字节序列。
    pub fn decode(bytes: &[u8]) -> Result<Self, ConfigError> {
        if bytes.len() < HEADER_LEN {
            return Err(ConfigError::Truncated);
        }
        if bytes[0..4] != CONFIG_MAGIC {
            return Err(ConfigError::BadMagic);
        }
        if bytes[4] != CONFIG_VERSION {
            return Err(ConfigError::UnsupportedVersion(bytes[4]));
        }
        let flags = bytes[5];
        if flags & !KNOWN_FLAGS != 0 {
            return Err(ConfigError::UnknownFlags(flags & !KNOWN_FLAGS));
        }
        let count = usize::from(bytes[15]);
        if count > MAX_PROTECTED_ALLOWLIST {
            return Err(ConfigError::TooManyAllowlistEntries(count));
        }
        let (mut offset, mut allowlist) = (HEADER_LEN, Vec::with_capacity(count));
        for _ in 0..count {
            let len = usize::from(*bytes.get(offset).ok_or(ConfigError::Truncated)?);
            let start = offset + 1;
            let end = start.checked_add(len).ok_or(ConfigError::Truncated)?;
            let raw = bytes.get(start..end).ok_or(ConfigError::Truncated)?;
            let id = std::str::from_utf8(raw)
                .map_err(|_| ConfigError::InvalidBlockId("<non-utf8>".into()))?;
            allowlist.push(id.to_owned());
            offset = end;
        }
        if offset != bytes.len() {
            return Err(ConfigError::TrailingBytes(bytes.len() - offset));
        }
        let min_durability_reserve = u32::from_le_bytes(
            bytes[10..14]
                .try_into()
                .map_err(|_| ConfigError::Truncated)?,
        );
        let settings = Self {
            vein_enabled: flags & FLAG_VEIN_ENABLED != 0,
            shape_mode: decode_shape(bytes[6])?,
            adjacency: decode_adjacency(bytes[7])?,
            max_blocks: u16::from_le_bytes([bytes[8], bytes[9]]),
            min_durability_reserve,
            protect_special: flags & FLAG_PROTECT_SPECIAL != 0,
            stair_steps: bytes[14],
            protected_allowlist: allowlist,
        };
        settings.validate()?;
        Ok(settings)
    }
}
