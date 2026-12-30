//! 信标与潮涌核心状态的紧凑二进制编解码与校验，以及共用编解码原语。
//!
//! 固定使用小端序与 64 位 [`Coord`]（`i64`）；拒绝截断、尾随字节、未知版本与非法不变量。

use mw_coord::Coord;

use crate::beacon_conduit::{
    BeaconPower, BeaconSelection, BeaconState, ConduitStatus, RgbColor, BEACON_MAX_PYRAMID_LAYERS,
    CONDUIT_MAX_FRAME_BLOCKS,
};
pub use crate::wither_boss_codec::{decode_wither_boss_state, encode_wither_boss_state};

/// 编解码记录格式版本号。
pub const BOSS_BEACON_CODEC_VERSION: u8 = 1;
/// 单条 `BTreeMap` 记录允许的最大条目数，防止异常输入耗尽内存。
pub const MAX_CODEC_MAP_ENTRIES: usize = 1_024;

pub(crate) const TAG_BEACON: u8 = 0xB1;
pub(crate) const TAG_CONDUIT: u8 = 0xC1;
pub(crate) const TAG_WITHER: u8 = 0xD1;
pub(crate) const TAG_DEEP_WARDEN: u8 = 0xE1;

/// 紧凑二进制写入器（小端序）。
pub(crate) struct CodecWriter {
    buf: Vec<u8>,
}

impl CodecWriter {
    pub(crate) fn with_header(tag: u8) -> Self {
        Self {
            buf: vec![BOSS_BEACON_CODEC_VERSION, tag],
        }
    }

    pub(crate) fn put_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub(crate) fn put_bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    pub(crate) fn put_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn put_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn put_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn put_coord3(&mut self, pos: [Coord; 3]) {
        for axis in pos {
            self.buf.extend_from_slice(&axis.to_le_bytes());
        }
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.buf
    }
}

/// 严格二进制读取器（小端序，拒绝越界与尾随数据）。
pub(crate) struct CodecReader<'a> {
    rest: &'a [u8],
}

impl<'a> CodecReader<'a> {
    pub(crate) fn new(bytes: &'a [u8], expected_tag: u8) -> Result<Self, String> {
        let mut reader = Self { rest: bytes };
        let version = reader.u8()?;
        if version != BOSS_BEACON_CODEC_VERSION {
            return Err(format!("unsupported codec version: {version}"));
        }
        let tag = reader.u8()?;
        if tag != expected_tag {
            return Err(format!(
                "unexpected record tag: expected {expected_tag:#x}, got {tag:#x}"
            ));
        }
        Ok(reader)
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, tail) = self
            .rest
            .split_at_checked(N)
            .ok_or_else(|| "truncated codec record".to_string())?;
        self.rest = tail;
        head.try_into().map_err(|_| "invalid slice length".into())
    }

    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }

    pub(crate) fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("invalid boolean byte: {other}")),
        }
    }

    pub(crate) fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take()?))
    }

    pub(crate) fn coord3(&mut self) -> Result<[Coord; 3], String> {
        Ok([
            Coord::from_le_bytes(self.take()?),
            Coord::from_le_bytes(self.take()?),
            Coord::from_le_bytes(self.take()?),
        ])
    }

    pub(crate) fn finish<T>(self, value: T) -> Result<T, String> {
        if self.rest.is_empty() {
            Ok(value)
        } else {
            Err(format!(
                "trailing bytes in codec record: {}",
                self.rest.len()
            ))
        }
    }
}

fn power_to_tag(power: BeaconPower) -> u8 {
    match power {
        BeaconPower::Speed => 0,
        BeaconPower::Haste => 1,
        BeaconPower::Resistance => 2,
        BeaconPower::JumpBoost => 3,
        BeaconPower::Strength => 4,
        BeaconPower::Regeneration => 5,
    }
}

fn power_from_tag(tag: u8) -> Result<BeaconPower, String> {
    match tag {
        0 => Ok(BeaconPower::Speed),
        1 => Ok(BeaconPower::Haste),
        2 => Ok(BeaconPower::Resistance),
        3 => Ok(BeaconPower::JumpBoost),
        4 => Ok(BeaconPower::Strength),
        5 => Ok(BeaconPower::Regeneration),
        _ => Err(format!("invalid beacon power tag: {tag}")),
    }
}

/// 将 [`BeaconState`] 编码为紧凑二进制字节流。
pub fn encode_beacon_state(state: &BeaconState) -> Vec<u8> {
    let mut w = CodecWriter::with_header(TAG_BEACON);
    w.put_coord3(state.pos);
    w.put_u8(state.valid_layers);
    w.put_bool(state.sky_clear);
    w.put_u8(state.beam_color.r);
    w.put_u8(state.beam_color.g);
    w.put_u8(state.beam_color.b);
    match state.selection {
        None => w.put_u8(0),
        Some(sel) => {
            w.put_u8(1);
            w.put_u8(power_to_tag(sel.primary));
            match sel.secondary {
                None => w.put_u8(0),
                Some(sec) => {
                    w.put_u8(1);
                    w.put_u8(power_to_tag(sec));
                }
            }
        }
    }
    w.finish()
}

/// 解码并校验 [`BeaconState`] 字节流。
pub fn decode_beacon_state(bytes: &[u8]) -> Result<BeaconState, String> {
    let mut r = CodecReader::new(bytes, TAG_BEACON)?;
    let pos = r.coord3()?;
    let valid_layers = r.u8()?;
    if valid_layers > BEACON_MAX_PYRAMID_LAYERS {
        return Err(format!("invalid beacon pyramid layers: {valid_layers}"));
    }
    let sky_clear = r.bool()?;
    let beam_color = RgbColor::new(r.u8()?, r.u8()?, r.u8()?);
    let selection = match r.u8()? {
        0 => None,
        1 => {
            let primary = power_from_tag(r.u8()?)?;
            if !primary.can_be_primary() {
                return Err("regeneration cannot be beacon primary power".into());
            }
            let secondary = match r.u8()? {
                0 => None,
                1 => Some(power_from_tag(r.u8()?)?),
                other => return Err(format!("invalid beacon secondary flag: {other}")),
            };
            Some(BeaconSelection { primary, secondary })
        }
        other => return Err(format!("invalid beacon selection flag: {other}")),
    };
    r.finish(BeaconState {
        pos,
        valid_layers,
        sky_clear,
        beam_color,
        selection,
    })
}

/// 将 [`ConduitStatus`] 编码为紧凑二进制字节流。
pub fn encode_conduit_status(status: &ConduitStatus) -> Vec<u8> {
    let mut w = CodecWriter::with_header(TAG_CONDUIT);
    w.put_bool(status.active);
    w.put_u8(status.frame_blocks);
    w.put_u64(status.radius);
    w.put_bool(status.grants_water_breathing);
    w.put_bool(status.grants_night_vision);
    w.put_bool(status.grants_haste);
    w.put_bool(status.can_attack_hostiles);
    w.put_u64(status.attack_range);
    w.put_u32(status.attack_damage);
    w.finish()
}

/// 解码并校验 [`ConduitStatus`] 字节流。
pub fn decode_conduit_status(bytes: &[u8]) -> Result<ConduitStatus, String> {
    let mut r = CodecReader::new(bytes, TAG_CONDUIT)?;
    let status = ConduitStatus {
        active: r.bool()?,
        frame_blocks: r.u8()?,
        radius: r.u64()?,
        grants_water_breathing: r.bool()?,
        grants_night_vision: r.bool()?,
        grants_haste: r.bool()?,
        can_attack_hostiles: r.bool()?,
        attack_range: r.u64()?,
        attack_damage: r.u32()?,
    };
    if status.frame_blocks > CONDUIT_MAX_FRAME_BLOCKS {
        return Err(format!(
            "invalid conduit frame blocks: {}",
            status.frame_blocks
        ));
    }
    if !status.active
        && (status.radius != 0
            || status.grants_water_breathing
            || status.grants_night_vision
            || status.grants_haste
            || status.can_attack_hostiles
            || status.attack_range != 0
            || status.attack_damage != 0)
    {
        return Err("inactive conduit cannot grant effects or attack".into());
    }
    if status.can_attack_hostiles && status.frame_blocks < CONDUIT_MAX_FRAME_BLOCKS {
        return Err("conduit requires full frame to attack hostiles".into());
    }
    r.finish(status)
}
