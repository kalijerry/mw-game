//! 生存便利装备与背包升级开关及状态的紧凑二进制编解码。
//!
//! 可选免死锚点使用 64 位 [`mw_coord::Coord`] 经 [`mw_coord::put3`] / [`mw_coord::take3`] 编码。

use mw_coord::{put3, take3};

use super::auto_repair::RepairTier;
use super::death_ward::{DeathWard, DeathWardState, WardPos};
use super::mobility_tier::MobilityEra;
use super::state::{
    validate_survival_gear, GearCodecError, SurvivalGearState, SurvivalGearSwitches,
};

/// 载荷魔数（4 字节）。
pub const STATE_MAGIC: [u8; 4] = *b"SGQ1";
/// 当前载荷版本号。
pub const STATE_VERSION: u8 = 1;

const WARD_STATE_READY: u8 = 0;
const WARD_STATE_COOLDOWN: u8 = 1;
const WARD_STATE_DEPLETED: u8 = 2;

const fn encode_repair_tier(tier: RepairTier) -> u8 {
    match tier {
        RepairTier::Patch => 0,
        RepairTier::Maintain => 1,
        RepairTier::Full => 2,
    }
}

const fn decode_repair_tier(code: u8) -> Result<RepairTier, GearCodecError> {
    match code {
        0 => Ok(RepairTier::Patch),
        1 => Ok(RepairTier::Maintain),
        2 => Ok(RepairTier::Full),
        other => Err(GearCodecError::InvalidRepairTier(other)),
    }
}

const fn decode_mobility_era(code: u8) -> Result<MobilityEra, GearCodecError> {
    match code {
        0 => Ok(MobilityEra::Baseline),
        1 => Ok(MobilityEra::Enhanced),
        2 => Ok(MobilityEra::Glider),
        3 => Ok(MobilityEra::Flight),
        other => Err(GearCodecError::InvalidMobilityEra(other)),
    }
}

/// 校验并将 [`SurvivalGearState`] 编码为紧凑二进制载荷。
pub fn encode_survival_gear(state: &SurvivalGearState) -> Result<Vec<u8>, GearCodecError> {
    validate_survival_gear(state)?;
    let mut out = Vec::with_capacity(48);
    out.extend_from_slice(&STATE_MAGIC);
    out.push(STATE_VERSION);
    out.push(state.switches.to_flags());
    out.push(encode_repair_tier(state.repair_tier));
    out.push(state.mobility_era as u8);
    out.extend_from_slice(&state.feed_ready_at_ms.to_le_bytes());
    out.extend_from_slice(&state.hover_remaining_ms.to_le_bytes());
    out.extend_from_slice(&state.death_ward.charges.to_le_bytes());
    out.extend_from_slice(&state.death_ward.max_charges.to_le_bytes());
    out.extend_from_slice(&state.death_ward.cooldown_ms.to_le_bytes());
    match state.death_ward.state {
        DeathWardState::Ready => out.push(WARD_STATE_READY),
        DeathWardState::Cooldown { ready_at_ms } => {
            out.push(WARD_STATE_COOLDOWN);
            out.extend_from_slice(&ready_at_ms.to_le_bytes());
        }
        DeathWardState::Depleted => out.push(WARD_STATE_DEPLETED),
    }
    match state.death_ward.anchor {
        None => out.push(0),
        Some(pos) => {
            out.push(1);
            put3(&mut out, [pos.x, pos.y, pos.z]);
        }
    }
    Ok(out)
}

fn take_byte(input: &mut &[u8]) -> Result<u8, GearCodecError> {
    let (&b, rest) = input.split_first().ok_or(GearCodecError::Truncated)?;
    *input = rest;
    Ok(b)
}

fn take_array<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], GearCodecError> {
    if input.len() < N {
        return Err(GearCodecError::Truncated);
    }
    let (head, rest) = input.split_at(N);
    *input = rest;
    head.try_into().map_err(|_| GearCodecError::Truncated)
}

fn take_u32(input: &mut &[u8]) -> Result<u32, GearCodecError> {
    Ok(u32::from_le_bytes(take_array::<4>(input)?))
}

fn take_u64(input: &mut &[u8]) -> Result<u64, GearCodecError> {
    Ok(u64::from_le_bytes(take_array::<8>(input)?))
}

/// 从紧凑二进制载荷解码并校验 [`SurvivalGearState`]。
pub fn decode_survival_gear(mut input: &[u8]) -> Result<SurvivalGearState, GearCodecError> {
    let input = &mut input;
    if take_array::<4>(input)? != STATE_MAGIC {
        return Err(GearCodecError::BadMagic);
    }
    let version = take_byte(input)?;
    if version != STATE_VERSION {
        return Err(GearCodecError::UnsupportedVersion(version));
    }
    let switches = SurvivalGearSwitches::from_flags(take_byte(input)?)?;
    let repair_tier = decode_repair_tier(take_byte(input)?)?;
    let mobility_era = decode_mobility_era(take_byte(input)?)?;
    let feed_ready_at_ms = take_u64(input)?;
    let hover_remaining_ms = take_u32(input)?;
    let charges = take_u32(input)?;
    let max_charges = take_u32(input)?;
    let cooldown_ms = take_u64(input)?;
    let state = match take_byte(input)? {
        WARD_STATE_READY => DeathWardState::Ready,
        WARD_STATE_COOLDOWN => DeathWardState::Cooldown {
            ready_at_ms: take_u64(input)?,
        },
        WARD_STATE_DEPLETED => DeathWardState::Depleted,
        other => return Err(GearCodecError::InvalidWardState(other)),
    };
    let anchor = match take_byte(input)? {
        0 => None,
        1 => {
            let [x, y, z] = take3(input).map_err(|_| GearCodecError::InvalidCoord)?;
            Some(WardPos::new(x, y, z))
        }
        other => return Err(GearCodecError::InvalidAnchorFlag(other)),
    };
    if !input.is_empty() {
        return Err(GearCodecError::TrailingBytes);
    }
    let decoded = SurvivalGearState {
        switches,
        repair_tier,
        mobility_era,
        feed_ready_at_ms,
        hover_remaining_ms,
        death_ward: DeathWard {
            charges,
            max_charges,
            cooldown_ms,
            anchor,
            state,
        },
    };
    validate_survival_gear(&decoded)?;
    Ok(decoded)
}
