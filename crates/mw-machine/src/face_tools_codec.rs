//! 配置复制卡与面调试配置的紧凑二进制编解码与校验规则。
//!
//! 复用 `mw_save::{Reader, Writer}` 读写小端字节流，便于单机剪贴板持久化与
//! 联机命令传输共享同一套无副作用、可严格校验的二进制格式。

use crate::face_mode::FACE_STEPS;
use crate::face_tools::{FaceConfig, MachineConfigCard};
use crate::recipe::ItemId;
use mw_save::{Reader, Writer};
use std::fmt;

/// 配置复制卡二进制魔数。
pub const CONFIG_CARD_MAGIC: [u8; 4] = *b"MWCC";
/// 当前配置复制卡二进制格式版本号。
pub const CONFIG_CARD_VERSION: u8 = 1;
/// `machine_kind` 字段允许的最大 UTF-8 字节长度。
pub const MAX_KIND_BYTES: usize = 64;
/// `allowed_inputs` 列表允许的最大条目数。
pub const MAX_ALLOWED_INPUTS: usize = 256;

const FACES_MASK: u16 = 0x0fff;
const FLAG_FORBID_BACKFEED: u8 = 1 << 0;
const FLAG_FILTER_TO_RECIPE: u8 = 1 << 1;
const FLAG_HAS_AUTO_OUTPUT: u8 = 1 << 2;
const FLAG_HAS_STACK_LIMIT: u8 = 1 << 3;
const KNOWN_FLAGS_MASK: u8 =
    FLAG_FORBID_BACKFEED | FLAG_FILTER_TO_RECIPE | FLAG_HAS_AUTO_OUTPUT | FLAG_HAS_STACK_LIMIT;

/// 配置复制卡或面调试配置编解码与校验失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardCodecError {
    /// 魔数不匹配或头部字节不足。
    BadMagic,
    /// 格式版本号不受支持。
    UnsupportedVersion(u8),
    /// `machine_kind` 为空、超过 [`MAX_KIND_BYTES`] 或不是合法 UTF-8。
    InvalidKind,
    /// 六面打包值包含超出 12 位的高位杂散位。
    InvalidFacesMask,
    /// 自动输出面编号超出 `0..6`。
    InvalidAutoOutputFace(u8),
    /// 标志字节包含未定义的保留位。
    UnknownFlags(u8),
    /// 原料过滤清单条目数超过 [`MAX_ALLOWED_INPUTS`]。
    TooManyAllowedInputs(usize),
    /// 数据提前结束、可选标记非法或存在多余尾部字节。
    MalformedPayload,
}

impl fmt::Display for CardCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "配置卡魔数不匹配"),
            Self::UnsupportedVersion(v) => write!(f, "不支持的配置卡版本: {v}"),
            Self::InvalidKind => write!(f, "机器种类标识为空、过长或非合法 UTF-8"),
            Self::InvalidFacesMask => write!(f, "六面打包值包含非法高位"),
            Self::InvalidAutoOutputFace(face) => write!(f, "自动输出面编号越界: {face}"),
            Self::UnknownFlags(flags) => write!(f, "存在未知标志位: {flags:#04x}"),
            Self::TooManyAllowedInputs(n) => write!(f, "允许输入清单过长: {n}"),
            Self::MalformedPayload => write!(f, "配置卡字节流格式损坏"),
        }
    }
}

impl std::error::Error for CardCodecError {}

/// 校验 [`FaceConfig`] 的字段合法性。
pub fn validate_face_config(cfg: &FaceConfig) -> Result<(), CardCodecError> {
    if cfg.faces & !FACES_MASK != 0 {
        return Err(CardCodecError::InvalidFacesMask);
    }
    if let Some(face) = cfg.auto_output_face {
        if face >= FACE_STEPS.len() {
            return Err(CardCodecError::InvalidAutoOutputFace(
                face.min(usize::from(u8::MAX)) as u8,
            ));
        }
    }
    Ok(())
}

/// 校验 [`MachineConfigCard`] 的全部字段合法性。
pub fn validate_config_card(card: &MachineConfigCard) -> Result<(), CardCodecError> {
    if card.machine_kind.is_empty() || card.machine_kind.len() > MAX_KIND_BYTES {
        return Err(CardCodecError::InvalidKind);
    }
    validate_face_config(&card.face_config)?;
    if let Some(list) = &card.allowed_inputs {
        if list.len() > MAX_ALLOWED_INPUTS {
            return Err(CardCodecError::TooManyAllowedInputs(list.len()));
        }
    }
    Ok(())
}

fn write_face_config(w: &mut Writer, cfg: &FaceConfig) {
    let mut flags = 0u8;
    if cfg.forbid_output_backfeed {
        flags |= FLAG_FORBID_BACKFEED;
    }
    if cfg.filter_to_recipe {
        flags |= FLAG_FILTER_TO_RECIPE;
    }
    if cfg.auto_output_face.is_some() {
        flags |= FLAG_HAS_AUTO_OUTPUT;
    }
    if cfg.single_stack_limit.is_some() {
        flags |= FLAG_HAS_STACK_LIMIT;
    }

    w.u16(cfg.faces).u8(flags);
    if let Some(face) = cfg.auto_output_face {
        w.u8(face as u8);
    }
    if let Some(limit) = cfg.single_stack_limit {
        w.u32(limit);
    }
}

fn read_face_config(r: &mut Reader<'_>) -> Result<FaceConfig, CardCodecError> {
    let faces = r.u16().map_err(|_| CardCodecError::MalformedPayload)?;
    if faces & !FACES_MASK != 0 {
        return Err(CardCodecError::InvalidFacesMask);
    }
    let flags = r.u8().map_err(|_| CardCodecError::MalformedPayload)?;
    if flags & !KNOWN_FLAGS_MASK != 0 {
        return Err(CardCodecError::UnknownFlags(flags & !KNOWN_FLAGS_MASK));
    }

    let auto_output_face = if flags & FLAG_HAS_AUTO_OUTPUT != 0 {
        let face = r.u8().map_err(|_| CardCodecError::MalformedPayload)?;
        if usize::from(face) >= FACE_STEPS.len() {
            return Err(CardCodecError::InvalidAutoOutputFace(face));
        }
        Some(usize::from(face))
    } else {
        None
    };

    let single_stack_limit = if flags & FLAG_HAS_STACK_LIMIT != 0 {
        Some(r.u32().map_err(|_| CardCodecError::MalformedPayload)?)
    } else {
        None
    };

    Ok(FaceConfig {
        faces,
        auto_output_face,
        forbid_output_backfeed: flags & FLAG_FORBID_BACKFEED != 0,
        filter_to_recipe: flags & FLAG_FILTER_TO_RECIPE != 0,
        single_stack_limit,
    })
}

/// 将 [`FaceConfig`] 编码为紧凑小端字节串。
pub fn encode_face_config(cfg: &FaceConfig) -> Result<Vec<u8>, CardCodecError> {
    validate_face_config(cfg)?;
    let mut w = Writer::new();
    write_face_config(&mut w, cfg);
    Ok(w.finish())
}

/// 从紧凑小端字节串解码并校验 [`FaceConfig`]，拒绝多余尾部字节。
pub fn decode_face_config(bytes: &[u8]) -> Result<FaceConfig, CardCodecError> {
    let mut r = Reader::new(bytes);
    let cfg = read_face_config(&mut r)?;
    if !r.is_empty() {
        return Err(CardCodecError::MalformedPayload);
    }
    Ok(cfg)
}

/// 将 [`MachineConfigCard`] 编码为带魔数与版本的紧凑二进制字节串。
///
/// 编码时会对 `allowed_inputs` 副本做排序与去重，确保相同语义的卡片字节一致。
pub fn encode_config_card(card: &MachineConfigCard) -> Result<Vec<u8>, CardCodecError> {
    validate_config_card(card)?;
    let mut w = Writer::new();
    for b in CONFIG_CARD_MAGIC {
        w.u8(b);
    }
    w.u8(CONFIG_CARD_VERSION);
    w.str(&card.machine_kind);

    match card.recipe_id {
        None => {
            w.u8(0);
        }
        Some(id) => {
            w.u8(1).u32(id);
        }
    }

    write_face_config(&mut w, &card.face_config);

    match &card.allowed_inputs {
        None => {
            w.u8(0);
        }
        Some(items) => {
            let mut normalized = items.clone();
            normalized.sort_unstable();
            normalized.dedup();
            w.u8(1).u32(normalized.len() as u32);
            for item in normalized {
                w.u32(item);
            }
        }
    }

    Ok(w.finish())
}

/// 从二进制字节串解码并严格校验 [`MachineConfigCard`]。
pub fn decode_config_card(bytes: &[u8]) -> Result<MachineConfigCard, CardCodecError> {
    if bytes.len() < CONFIG_CARD_MAGIC.len() + 1 {
        return Err(CardCodecError::BadMagic);
    }
    if bytes[..CONFIG_CARD_MAGIC.len()] != CONFIG_CARD_MAGIC {
        return Err(CardCodecError::BadMagic);
    }
    let version = bytes[CONFIG_CARD_MAGIC.len()];
    if version != CONFIG_CARD_VERSION {
        return Err(CardCodecError::UnsupportedVersion(version));
    }

    let mut r = Reader::new(&bytes[CONFIG_CARD_MAGIC.len() + 1..]);
    let kind_len = r.u32().map_err(|_| CardCodecError::MalformedPayload)? as usize;
    if kind_len == 0 || kind_len > MAX_KIND_BYTES {
        return Err(CardCodecError::InvalidKind);
    }
    let mut kind_bytes = Vec::with_capacity(kind_len);
    for _ in 0..kind_len {
        kind_bytes.push(r.u8().map_err(|_| CardCodecError::MalformedPayload)?);
    }
    let machine_kind = String::from_utf8(kind_bytes).map_err(|_| CardCodecError::InvalidKind)?;

    let recipe_id = match r.u8().map_err(|_| CardCodecError::MalformedPayload)? {
        0 => None,
        1 => Some(r.u32().map_err(|_| CardCodecError::MalformedPayload)?),
        _ => return Err(CardCodecError::MalformedPayload),
    };

    let face_config = read_face_config(&mut r)?;

    let allowed_inputs = match r.u8().map_err(|_| CardCodecError::MalformedPayload)? {
        0 => None,
        1 => {
            let count = r.u32().map_err(|_| CardCodecError::MalformedPayload)? as usize;
            if count > MAX_ALLOWED_INPUTS {
                return Err(CardCodecError::TooManyAllowedInputs(count));
            }
            let mut items: Vec<ItemId> = Vec::with_capacity(count);
            for _ in 0..count {
                items.push(r.u32().map_err(|_| CardCodecError::MalformedPayload)?);
            }
            items.sort_unstable();
            items.dedup();
            Some(items)
        }
        _ => return Err(CardCodecError::MalformedPayload),
    };

    if !r.is_empty() {
        return Err(CardCodecError::MalformedPayload);
    }

    Ok(MachineConfigCard {
        machine_kind,
        recipe_id,
        face_config,
        allowed_inputs,
    })
}
