//! 自动化注魔/炼金多方块状态快照与催化剂消耗记录的紧凑二进制编解码。
//!
//! 全部使用固定小端序整数与显式长度上限，无外部依赖、无浮点、无平台字节序依赖，
//! 可直接用于联机快照同步、存档嵌入与回放校验。

use crate::infusion::{Stability, MAX_SIDE};
use crate::magic_alchemy_stability::{InstabilityRisk, MultiblockStability};
use crate::magic_alchemy_types::{AbortReason, MultiblockPhase, MultiblockView};
use crate::magic_alchemy_validate::{check_key, check_unpaired};
pub use crate::magic_alchemy_validate::{
    decode_spectrum, encode_spectrum, plan_catalyst_consumption, validate_all_catalyst_rules,
    validate_catalyst_rule, validate_stability, validate_view, CatalystConsumption, CodecError,
    MAX_KEY_BYTES, SPECTRUM_BYTES,
};

/// 二进制帧魔数：`MWAL`（mw-game alchemy codec）。
pub const CODEC_MAGIC: [u8; 4] = *b"MWAL";
/// 当前编解码协议版本号。
pub const CODEC_VERSION: u8 = 1;
const KIND_VIEW: u8 = 1;
const KIND_CATALYST: u8 = 2;

/// 校验并编码 `MultiblockView` 为紧凑二进制帧。
pub fn encode_view(view: &MultiblockView) -> Result<Vec<u8>, CodecError> {
    validate_view(view)?;
    let mut buf = Vec::with_capacity(96);
    write_header(&mut buf, KIND_VIEW);
    write_phase(&mut buf, view.phase);
    let flags = u8::from(view.recipe_id.is_some())
        | (u8::from(view.stability.is_some()) << 1)
        | (u8::from(view.has_output) << 2)
        | (u8::from(view.has_rollback) << 3);
    buf.push(flags);
    if let Some(id) = &view.recipe_id {
        write_str(&mut buf, id, "recipe_id")?;
    }
    if let Some(stab) = &view.stability {
        buf.extend_from_slice(&stab.base.value.to_le_bytes());
        buf.extend_from_slice(&stab.stabilizer_bonus.to_le_bytes());
        buf.extend_from_slice(&stab.required.to_le_bytes());
        buf.push(stab.unpaired.len() as u8);
        for &idx in &stab.unpaired {
            buf.push(idx as u8);
        }
    }
    buf.extend_from_slice(&view.elapsed_ms.to_le_bytes());
    buf.extend_from_slice(&view.total_ms.to_le_bytes());
    buf.extend_from_slice(&encode_spectrum(&view.missing_essence));
    Ok(buf)
}

/// 解码并校验 `MultiblockView` 二进制帧。
pub fn decode_view(bytes: &[u8]) -> Result<MultiblockView, CodecError> {
    let mut cur = Reader::new(bytes);
    cur.read_header(KIND_VIEW)?;
    let phase = cur.read_phase()?;
    let flags = cur.read_u8()?;
    let recipe_id = if flags & 1 != 0 {
        Some(cur.read_str("recipe_id")?)
    } else {
        None
    };
    let stability = if flags & 2 != 0 {
        Some(cur.read_stability()?)
    } else {
        None
    };
    let elapsed_ms = cur.read_u64()?;
    let total_ms = cur.read_u64()?;
    let missing_essence = decode_spectrum(cur.take(SPECTRUM_BYTES)?)?;
    cur.finish()?;
    let view = MultiblockView {
        phase,
        recipe_id,
        stability,
        elapsed_ms,
        total_ms,
        missing_essence,
        has_output: flags & 4 != 0,
        has_rollback: flags & 8 != 0,
    };
    validate_view(&view)?;
    Ok(view)
}

/// 编码 `CatalystConsumption` 记录为紧凑二进制帧。
pub fn encode_consumption(rec: &CatalystConsumption) -> Result<Vec<u8>, CodecError> {
    check_key(&rec.rule_id, "rule_id")?;
    check_key(&rec.catalyst_key, "catalyst_key")?;
    if rec.effective_power_pct > 100 {
        return Err(CodecError::InvalidField {
            field: "effective_power_pct",
            reason: "must be within 0..=100",
        });
    }
    let mut buf = Vec::with_capacity(64);
    write_header(&mut buf, KIND_CATALYST);
    write_str(&mut buf, &rec.rule_id, "rule_id")?;
    write_str(&mut buf, &rec.catalyst_key, "catalyst_key")?;
    buf.extend_from_slice(&rec.consumed.to_le_bytes());
    buf.extend_from_slice(&rec.effective_ms.to_le_bytes());
    buf.push(rec.effective_power_pct);
    Ok(buf)
}

/// 解码并校验 `CatalystConsumption` 二进制帧。
pub fn decode_consumption(bytes: &[u8]) -> Result<CatalystConsumption, CodecError> {
    let mut cur = Reader::new(bytes);
    cur.read_header(KIND_CATALYST)?;
    let rule_id = cur.read_str("rule_id")?;
    let catalyst_key = cur.read_str("catalyst_key")?;
    let c = cur.take(4)?;
    let consumed = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
    let effective_ms = cur.read_u64()?;
    let effective_power_pct = cur.read_u8()?;
    cur.finish()?;
    if effective_power_pct > 100 {
        return Err(CodecError::InvalidField {
            field: "effective_power_pct",
            reason: "must be within 0..=100",
        });
    }
    Ok(CatalystConsumption {
        rule_id,
        catalyst_key,
        consumed,
        effective_ms,
        effective_power_pct,
    })
}

fn write_header(buf: &mut Vec<u8>, kind: u8) {
    buf.extend_from_slice(&CODEC_MAGIC);
    buf.push(CODEC_VERSION);
    buf.push(kind);
}

fn write_str(buf: &mut Vec<u8>, s: &str, field: &'static str) -> Result<(), CodecError> {
    check_key(s, field)?;
    buf.push(s.len() as u8);
    buf.extend_from_slice(s.as_bytes());
    Ok(())
}

fn write_phase(buf: &mut Vec<u8>, phase: MultiblockPhase) {
    match phase {
        MultiblockPhase::Idle => buf.push(0),
        MultiblockPhase::Loading => buf.push(1),
        MultiblockPhase::Processing { elapsed_ms } => {
            buf.push(2);
            buf.extend_from_slice(&elapsed_ms.to_le_bytes());
        }
        MultiblockPhase::Completed => buf.push(3),
        MultiblockPhase::Aborted { reason } => {
            buf.push(4);
            let tag = match reason {
                AbortReason::CriticalInstability => 0,
                AbortReason::StabilityDropped => 1,
                AbortReason::ManualCancel => 2,
            };
            buf.push(tag);
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], CodecError> {
        let end = self.pos.checked_add(n).ok_or(CodecError::Truncated)?;
        let slice = self.bytes.get(self.pos..end).ok_or(CodecError::Truncated)?;
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, CodecError> {
        Ok(self.take(1)?[0])
    }

    fn read_i32(&mut self) -> Result<i32, CodecError> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, CodecError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_header(&mut self, expected_kind: u8) -> Result<(), CodecError> {
        if self.take(4)? != CODEC_MAGIC {
            return Err(CodecError::InvalidMagic);
        }
        let version = self.read_u8()?;
        if version != CODEC_VERSION {
            return Err(CodecError::UnsupportedVersion(version));
        }
        let found = self.read_u8()?;
        if found != expected_kind {
            return Err(CodecError::UnexpectedKind {
                expected: expected_kind,
                found,
            });
        }
        Ok(())
    }

    fn read_str(&mut self, field: &'static str) -> Result<String, CodecError> {
        let len = self.read_u8()? as usize;
        if len == 0 || len > MAX_KEY_BYTES {
            return Err(CodecError::InvalidString(field));
        }
        std::str::from_utf8(self.take(len)?)
            .map(str::to_owned)
            .map_err(|_| CodecError::InvalidString(field))
    }

    fn read_phase(&mut self) -> Result<MultiblockPhase, CodecError> {
        match self.read_u8()? {
            0 => Ok(MultiblockPhase::Idle),
            1 => Ok(MultiblockPhase::Loading),
            2 => Ok(MultiblockPhase::Processing {
                elapsed_ms: self.read_u64()?,
            }),
            3 => Ok(MultiblockPhase::Completed),
            4 => match self.read_u8()? {
                0 => Ok(MultiblockPhase::Aborted {
                    reason: AbortReason::CriticalInstability,
                }),
                1 => Ok(MultiblockPhase::Aborted {
                    reason: AbortReason::StabilityDropped,
                }),
                2 => Ok(MultiblockPhase::Aborted {
                    reason: AbortReason::ManualCancel,
                }),
                tag => Err(CodecError::InvalidTag {
                    field: "abort_reason",
                    tag,
                }),
            },
            tag => Err(CodecError::InvalidTag {
                field: "phase",
                tag,
            }),
        }
    }

    fn read_stability(&mut self) -> Result<MultiblockStability, CodecError> {
        let base_value = self.read_i32()?;
        let stabilizer_bonus = self.read_i32()?;
        let required = self.read_i32()?;
        let count = self.read_u8()? as usize;
        if count > MAX_SIDE {
            return Err(CodecError::InvalidField {
                field: "unpaired",
                reason: "exceeds MAX_SIDE",
            });
        }
        let mut unpaired = Vec::with_capacity(count);
        for _ in 0..count {
            unpaired.push(self.read_u8()? as usize);
        }
        check_unpaired(&unpaired)?;
        let effective = base_value.saturating_add(stabilizer_bonus);
        let deficit = required.saturating_sub(effective).max(0);
        let base = Stability {
            value: base_value,
            required,
            unpaired: unpaired.clone(),
        };
        Ok(MultiblockStability {
            base,
            stabilizer_bonus,
            effective,
            required,
            deficit,
            risk: InstabilityRisk::from_deficit(deficit),
            unpaired,
        })
    }

    fn finish(self) -> Result<(), CodecError> {
        if self.pos < self.bytes.len() {
            return Err(CodecError::TrailingBytes(self.bytes.len() - self.pos));
        }
        Ok(())
    }
}
