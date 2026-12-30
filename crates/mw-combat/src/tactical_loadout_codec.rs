//! 特色兵器协同状态机与子状态的确定性二进制快照编解码。
//!
//! 格式版本固定为 [`TACTICAL_CODEC_VERSION`]，全部整数字段采用小端序，
//! 世界坐标使用 64 位 [`Coord`]（毫米），解码时校验枚举标签、布尔标志、
//! 词条上限、窗口上限以及尾部多余字节。

use mw_coord::Coord;

use crate::tactical_loadout::{
    TacticalCooldowns, TacticalLoadout, TacticalSlot, WIND_LAUNCH_WINDOW_TICKS,
};
use crate::tactical_polearm::{TridentState, FULL_PERMILLE, TRIDENT_LOYALTY_MAX_LEVEL};
use crate::tactical_proj::{
    CrossbowChargeState, CROSSBOW_FIREWORK_MAX_PIERCE, CROSSBOW_FIREWORK_MAX_STARS,
};

/// 特色兵器快照编码格式版本号。
pub const TACTICAL_CODEC_VERSION: u8 = 1;

struct CodecReader<'a>(&'a [u8]);

impl<'a> CodecReader<'a> {
    fn new(bytes: &'a [u8]) -> Result<Self, String> {
        let mut reader = Self(bytes);
        let version = reader.byte()?;
        if version != TACTICAL_CODEC_VERSION {
            return Err("unknown tactical snapshot version".into());
        }
        Ok(reader)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self
            .0
            .split_at_checked(N)
            .ok_or("truncated tactical snapshot")?;
        self.0 = rest;
        head.try_into().map_err(|_| "invalid field size".into())
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.fixed::<1>()?[0])
    }

    fn flag(&mut self) -> Result<bool, String> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("invalid flag".into()),
        }
    }

    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.fixed()?))
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.fixed()?))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.fixed()?))
    }

    fn coord(&mut self) -> Result<Coord, String> {
        Ok(Coord::from_le_bytes(self.fixed()?))
    }

    fn end<T>(self, value: T) -> Result<T, String> {
        if self.0.is_empty() {
            Ok(value)
        } else {
            Err("trailing tactical snapshot data".into())
        }
    }
}

fn write_cooldowns(out: &mut Vec<u8>, cd: &TacticalCooldowns) {
    for slot in TacticalSlot::ALL {
        out.extend(cd.remaining(slot).to_le_bytes());
    }
}

fn read_cooldowns(r: &mut CodecReader<'_>) -> Result<TacticalCooldowns, String> {
    let mut cd = TacticalCooldowns::new();
    for slot in TacticalSlot::ALL {
        cd.set(slot, r.u32()?);
    }
    Ok(cd)
}

fn write_trident(out: &mut Vec<u8>, state: TridentState) {
    match state {
        TridentState::Idle => out.push(0),
        TridentState::Charging { ticks } => {
            out.push(1);
            out.extend(ticks.to_le_bytes());
        }
        TridentState::InFlight {
            underwater,
            elapsed_ticks,
            distance_mm,
        } => {
            out.push(2);
            out.push(u8::from(underwater));
            out.extend(elapsed_ticks.to_le_bytes());
            out.extend(distance_mm.to_le_bytes());
        }
        TridentState::Landed { embedded_at_mm } => {
            out.push(3);
            for axis in embedded_at_mm {
                out.extend(axis.to_le_bytes());
            }
        }
        TridentState::Returning {
            loyalty_level,
            progress_permille,
        } => {
            out.push(4);
            out.push(loyalty_level);
            out.extend(progress_permille.to_le_bytes());
        }
    }
}

fn read_trident(r: &mut CodecReader<'_>) -> Result<TridentState, String> {
    match r.byte()? {
        0 => Ok(TridentState::Idle),
        1 => Ok(TridentState::Charging { ticks: r.u32()? }),
        2 => Ok(TridentState::InFlight {
            underwater: r.flag()?,
            elapsed_ticks: r.u32()?,
            distance_mm: r.u64()?,
        }),
        3 => Ok(TridentState::Landed {
            embedded_at_mm: [r.coord()?, r.coord()?, r.coord()?],
        }),
        4 => {
            let loyalty_level = r.byte()?;
            let progress_permille = r.u16()?;
            if loyalty_level > TRIDENT_LOYALTY_MAX_LEVEL || progress_permille > FULL_PERMILLE {
                return Err("invalid trident return state".into());
            }
            Ok(TridentState::Returning {
                loyalty_level,
                progress_permille,
            })
        }
        _ => Err("invalid trident state".into()),
    }
}

fn write_crossbow(out: &mut Vec<u8>, state: CrossbowChargeState) {
    match state {
        CrossbowChargeState::Unloaded => out.push(0),
        CrossbowChargeState::Charging { ticks } => {
            out.push(1);
            out.extend(ticks.to_le_bytes());
        }
        CrossbowChargeState::LoadedFirework {
            star_count,
            pierce_level,
            multishot,
        } => {
            out.push(2);
            out.push(star_count);
            out.push(pierce_level);
            out.push(u8::from(multishot));
        }
    }
}

fn read_crossbow(r: &mut CodecReader<'_>) -> Result<CrossbowChargeState, String> {
    match r.byte()? {
        0 => Ok(CrossbowChargeState::Unloaded),
        1 => Ok(CrossbowChargeState::Charging { ticks: r.u32()? }),
        2 => {
            let star_count = r.byte()?;
            let pierce_level = r.byte()?;
            let multishot = r.flag()?;
            if star_count > CROSSBOW_FIREWORK_MAX_STARS
                || pierce_level > CROSSBOW_FIREWORK_MAX_PIERCE
            {
                return Err("invalid firework crossbow state".into());
            }
            Ok(CrossbowChargeState::LoadedFirework {
                star_count,
                pierce_level,
                multishot,
            })
        }
        _ => Err("invalid crossbow charge state".into()),
    }
}

impl TacticalCooldowns {
    /// 将全部特色兵器槽位冷却编码为带版本号的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(1 + TacticalSlot::ALL.len() * 4);
        out.push(TACTICAL_CODEC_VERSION);
        write_cooldowns(&mut out, self);
        out
    }

    /// 从快照字节序列解码全部特色兵器槽位冷却。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = CodecReader::new(bytes)?;
        let cd = read_cooldowns(&mut r)?;
        r.end(cd)
    }
}

impl TridentState {
    /// 将三叉戟状态机编码为带版本号的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(26);
        out.push(TACTICAL_CODEC_VERSION);
        write_trident(&mut out, *self);
        out
    }

    /// 从快照字节序列解码三叉戟状态机。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = CodecReader::new(bytes)?;
        let state = read_trident(&mut r)?;
        r.end(state)
    }
}

impl CrossbowChargeState {
    /// 将弩装填烟花弹蓄力状态编码为带版本号的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(6);
        out.push(TACTICAL_CODEC_VERSION);
        write_crossbow(&mut out, *self);
        out
    }

    /// 从快照字节序列解码弩装填烟花弹蓄力状态。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = CodecReader::new(bytes)?;
        let state = read_crossbow(&mut r)?;
        r.end(state)
    }
}

impl TacticalLoadout {
    /// 将完整特色兵器协同状态编码为带版本号的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(72);
        out.push(TACTICAL_CODEC_VERSION);
        write_cooldowns(&mut out, &self.cooldowns);
        write_trident(&mut out, self.trident_state);
        write_crossbow(&mut out, self.crossbow_state);
        out.extend(self.wind_launch_window_ticks.to_le_bytes());
        out.extend(self.target_slow_ticks.to_le_bytes());
        out.extend(self.target_freeze_ticks.to_le_bytes());
        out
    }

    /// 从快照字节序列解码完整特色兵器协同状态。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = CodecReader::new(bytes)?;
        let cooldowns = read_cooldowns(&mut r)?;
        let trident_state = read_trident(&mut r)?;
        let crossbow_state = read_crossbow(&mut r)?;
        let wind_launch_window_ticks = r.u32()?;
        if wind_launch_window_ticks > WIND_LAUNCH_WINDOW_TICKS {
            return Err("invalid wind launch window".into());
        }
        let target_slow_ticks = r.u32()?;
        let target_freeze_ticks = r.u32()?;
        r.end(Self {
            cooldowns,
            trident_state,
            crossbow_state,
            wind_launch_window_ticks,
            target_slow_ticks,
            target_freeze_ticks,
        })
    }
}
