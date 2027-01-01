//! 超平坦层配置、`WorldOptions` 文本/二进制编解码与极限阵亡玩家集合编解码。

use super::{is_valid_token, LandscapeSelection, WorldOptions, WorldPresetKind};
use crate::{Difficulty, GameMode};
use std::collections::BTreeSet;

/// 超平坦最多允许的层数。
pub const MAX_FLAT_LAYERS: usize = 16;

/// 超平坦总高度上限（格）。
pub const MAX_FLAT_HEIGHT: u16 = 256;

/// 单个超平坦地层的方块与厚度（纯整数，无截断）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatLayer {
    /// 稳定方块名（如 `bedrock`、`stone`、`dirt`、`grass` 或 `base:stone`）。
    pub block: String,
    /// 该层厚度（`1..=256`）。
    pub thickness: u16,
}

impl FlatLayer {
    /// 构造并校验单层厚度。
    pub fn new(block: impl Into<String>, thickness: u16) -> Result<Self, String> {
        let block = block.into().trim().to_ascii_lowercase();
        if !is_valid_token(&block) {
            return Err(format!("invalid flat layer block: {block}"));
        }
        if thickness == 0 || thickness > MAX_FLAT_HEIGHT {
            return Err(format!(
                "flat layer thickness out of range (1..={MAX_FLAT_HEIGHT}): {thickness}"
            ));
        }
        Ok(Self { block, thickness })
    }
}

/// 默认超平坦层配置（总高 65 层，顶面 `y = 64`，与既有 `FLAT_SURFACE` 一致）。
#[must_use]
pub fn default_flat_layers() -> Vec<FlatLayer> {
    [("bedrock", 1), ("stone", 60), ("dirt", 3), ("grass", 1)]
        .into_iter()
        .map(|(block, thickness)| FlatLayer {
            block: block.to_owned(),
            thickness,
        })
        .collect()
}

/// 校验并计算超平坦层配置总高度。
pub fn validate_flat_layers(layers: &[FlatLayer]) -> Result<u16, String> {
    if layers.is_empty() || layers.len() > MAX_FLAT_LAYERS {
        return Err(format!(
            "flat layer count out of range (1..={MAX_FLAT_LAYERS})"
        ));
    }
    let mut total: u16 = 0;
    for layer in layers {
        if !is_valid_token(&layer.block) || layer.thickness == 0 {
            return Err(format!(
                "invalid flat layer: {}*{}",
                layer.block, layer.thickness
            ));
        }
        total = total
            .checked_add(layer.thickness)
            .filter(|&h| h <= MAX_FLAT_HEIGHT)
            .ok_or_else(|| format!("flat total height exceeds {MAX_FLAT_HEIGHT}"))?;
    }
    Ok(total)
}

/// 编码超平坦层配置为 `bedrock*1,stone*60,dirt*3,grass*1`。
pub fn encode_flat_layers(layers: &[FlatLayer]) -> Result<String, String> {
    validate_flat_layers(layers)?;
    Ok(layers
        .iter()
        .map(|l| format!("{}*{}", l.block, l.thickness))
        .collect::<Vec<_>>()
        .join(","))
}

/// 解析超平坦层配置文本。
pub fn decode_flat_layers(raw: &str) -> Result<Vec<FlatLayer>, String> {
    if raw.trim().is_empty() {
        return Err("flat layers must not be empty".to_owned());
    }
    let mut out = Vec::new();
    for (i, part) in raw.split(',').enumerate() {
        if i >= MAX_FLAT_LAYERS {
            return Err(format!("too many flat layers (max {MAX_FLAT_LAYERS})"));
        }
        let (block, thick) = part
            .split_once('*')
            .ok_or_else(|| format!("bad flat layer token: {part}"))?;
        let thickness = thick
            .parse::<u16>()
            .map_err(|_| format!("bad flat layer thickness: {thick}"))?;
        out.push(FlatLayer::new(block, thickness)?);
    }
    validate_flat_layers(&out)?;
    Ok(out)
}

// 只检查建档文本的形状。实际目录、定义与摘要匹配由权威宿主核实。
fn landscape_selection(id: &str, digest: &str) -> Result<LandscapeSelection, String> {
    let valid = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-');
    let (pack, path) = id.split_once(":presets/").ok_or("bad landscape id")?;
    if id.len() > 128
        || pack.is_empty()
        || pack.len() > 64
        || !pack.bytes().all(valid)
        || path
            .split('/')
            .any(|s| matches!(s, "" | "." | "..") || !s.bytes().all(|b| valid(b) || b == b'.'))
    {
        return Err(format!("bad landscape id: {id}"));
    }
    if digest.len() != 16 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("bad landscape digest".to_owned());
    }
    Ok(LandscapeSelection {
        id: id.to_owned(),
        digest: u64::from_str_radix(digest, 16).map_err(|_| "bad landscape digest")?,
    })
}

impl WorldOptions {
    /// 编码为规范键值对文本，供 `WorldMeta.records` 使用。
    #[must_use]
    pub fn encode_text(&self) -> String {
        let flat = encode_flat_layers(&self.flat_layers)
            .unwrap_or_else(|_| "bedrock*1,stone*60,dirt*3,grass*1".to_owned());
        let mut text = format!(
            "difficulty={};hardcore={};mode={};bonus_chest={};bonus_placed={};preset={};flat={};biome={}",
            self.effective_difficulty().word(),
            u8::from(self.hardcore),
            self.initial_mode.word(),
            u8::from(self.bonus_chest),
            u8::from(self.bonus_chest_placed),
            self.preset.word(),
            flat,
            self.single_biome,
        );
        if let Some(selected) = &self.landscape {
            text.push_str(&format!(
                ";landscape={};landscape_digest={:016x}",
                selected.id, selected.digest
            ));
        }
        text
    }

    /// 从 [`Self::encode_text`] 文本解码并强制执行极限难度锁定不变量。
    pub fn decode_text(text: &str) -> Result<Self, String> {
        let mut opts = Self::default();
        let (mut id, mut digest) = (None, None);
        for part in text.split(';').filter(|p| !p.trim().is_empty()) {
            let (k, v) = part
                .split_once('=')
                .ok_or_else(|| format!("bad world option entry: {part}"))?;
            let parse_bool = |raw: &str| match raw {
                "0" | "false" | "off" => Ok(false),
                "1" | "true" | "on" => Ok(true),
                _ => Err(format!("bad boolean for {k}: {raw}")),
            };
            match k.trim() {
                "difficulty" => {
                    opts.difficulty = Difficulty::from_word(v.trim())
                        .ok_or_else(|| format!("bad difficulty: {v}"))?;
                }
                "hardcore" => opts.hardcore = parse_bool(v.trim())?,
                "mode" => {
                    opts.initial_mode = GameMode::from_word(v.trim())
                        .ok_or_else(|| format!("bad initial mode: {v}"))?;
                }
                "bonus_chest" => opts.bonus_chest = parse_bool(v.trim())?,
                "bonus_placed" => opts.bonus_chest_placed = parse_bool(v.trim())?,
                "preset" => {
                    opts.preset = WorldPresetKind::from_word(v.trim())
                        .ok_or_else(|| format!("bad world preset: {v}"))?;
                }
                "landscape" if id.is_none() => id = Some(v),
                "landscape_digest" if digest.is_none() => digest = Some(v),
                "landscape" | "landscape_digest" => {
                    return Err(format!("duplicate world option: {k}"))
                }
                "flat" => opts.flat_layers = decode_flat_layers(v.trim())?,
                "biome" => {
                    let biome = v.trim().to_ascii_lowercase();
                    if !is_valid_token(&biome) {
                        return Err(format!("bad single biome slug: {v}"));
                    }
                    opts.single_biome = biome;
                }
                other => return Err(format!("unknown world option key: {other}")),
            }
        }
        opts.landscape = match (id, digest) {
            (None, None) => None,
            (Some(id), Some(digest)) if opts.preset == WorldPresetKind::Standard => {
                Some(landscape_selection(id, digest)?)
            }
            _ => return Err("incomplete or conflicting landscape selection".into()),
        };
        if opts.hardcore {
            opts.difficulty = Difficulty::Hard;
        }
        Ok(opts)
    }

    /// 编码为版本化字节串，供 `StateStore` 持久化。
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::from(*b"MWWO");
        out.push(1);
        let text = self.encode_text();
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
        out
    }

    /// 从 [`Self::to_bytes`] 解码。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 9 || &bytes[..4] != b"MWWO" || bytes[4] != 1 {
            return Err("bad world options header".to_owned());
        }
        let len = u32::from_le_bytes(bytes[5..9].try_into().unwrap()) as usize;
        let expected = 9usize
            .checked_add(len)
            .ok_or_else(|| "bad world options length".to_owned())?;
        if bytes.len() != expected {
            return Err("bad world options length".to_owned());
        }
        let text = std::str::from_utf8(&bytes[9..]).map_err(|_| "bad world options utf8")?;
        Self::decode_text(text)
    }
}

/// 编码极限硬核已阵亡玩家编号集合（升序、确定性）。
#[must_use]
pub fn encode_fallen_players(set: &BTreeSet<u64>) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + set.len() * 8);
    out.extend_from_slice(b"MWHF");
    out.extend_from_slice(&(set.len() as u32).to_le_bytes());
    for &id in set {
        out.extend_from_slice(&id.to_le_bytes());
    }
    out
}

/// 解码由 [`encode_fallen_players`] 产出的集合。
pub fn decode_fallen_players(bytes: &[u8]) -> Result<BTreeSet<u64>, String> {
    if bytes.len() < 8 || &bytes[..4] != b"MWHF" {
        return Err("bad hardcore fallen header".to_owned());
    }
    let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let expected = count
        .checked_mul(8)
        .and_then(|n| 8usize.checked_add(n))
        .ok_or_else(|| "bad hardcore fallen length".to_owned())?;
    if bytes.len() != expected {
        return Err("bad hardcore fallen length".to_owned());
    }
    let mut out = BTreeSet::new();
    for chunk in bytes[8..].chunks_exact(8) {
        out.insert(u64::from_le_bytes(chunk.try_into().unwrap()));
    }
    Ok(out)
}
