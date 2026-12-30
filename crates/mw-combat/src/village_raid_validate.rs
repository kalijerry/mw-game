//! 村落劫掠持久化快照的不变量校验与状态机编解码辅助。

use mw_coord::Coord;

use crate::village_raid::{
    total_waves_for_omen, wave_spec_for, RaidPhase, VillageRaidState, MAX_DISCOUNT_BPS,
    MAX_OMEN_LEVEL, MIN_OMEN_LEVEL,
};
use crate::village_raid_persist::{
    RaidPersistError, VillageRaidSnapshot, MAX_HERO_RECORDS, MAX_RAID_PARTICIPANTS,
};

const PHASE_PREPARING: u8 = 0;
const PHASE_ACTIVE: u8 = 1;
const PHASE_VICTORY: u8 = 2;
const PHASE_DEFEAT: u8 = 3;
const PHASE_EXPIRED: u8 = 4;

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn fixed<const N: usize>(&mut self) -> Result<[u8; N], RaidPersistError> {
        let (head, rest) = self
            .0
            .split_at_checked(N)
            .ok_or(RaidPersistError::Truncated)?;
        self.0 = rest;
        head.try_into().map_err(|_| RaidPersistError::Truncated)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, RaidPersistError> {
        Ok(self.fixed::<1>()?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, RaidPersistError> {
        Ok(u16::from_le_bytes(self.fixed()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, RaidPersistError> {
        Ok(u32::from_le_bytes(self.fixed()?))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, RaidPersistError> {
        Ok(u64::from_le_bytes(self.fixed()?))
    }

    pub(crate) fn coord(&mut self) -> Result<Coord, RaidPersistError> {
        Ok(Coord::from_le_bytes(self.fixed()?))
    }

    pub(crate) fn bool(&mut self, field: &'static str) -> Result<bool, RaidPersistError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(RaidPersistError::InvalidTag(field)),
        }
    }
}

pub(crate) fn validate_snapshot(snapshot: &VillageRaidSnapshot) -> Result<(), RaidPersistError> {
    let state = &snapshot.state;
    validate_state(state)?;
    if snapshot.participants.len() > MAX_RAID_PARTICIPANTS {
        return Err(RaidPersistError::TooManyEntries {
            field: "participants",
            count: snapshot.participants.len(),
        });
    }
    let allowed_mask = ((1u16 << state.total_waves) - 1) as u8;
    let mut kill_sum: u64 = 0;
    let mut seen_participants = Vec::with_capacity(snapshot.participants.len());
    for p in &snapshot.participants {
        if seen_participants.contains(&p.player_id) {
            return Err(RaidPersistError::DuplicatePlayerId(p.player_id));
        }
        seen_participants.push(p.player_id);
        if p.participated_waves_mask & !allowed_mask != 0 {
            return Err(RaidPersistError::InvalidWaveMask(p.participated_waves_mask));
        }
        kill_sum = kill_sum.saturating_add(u64::from(p.kills));
    }
    if kill_sum > u64::from(state.total_kills) {
        return Err(RaidPersistError::InvalidKillCount);
    }
    if snapshot.hero_records.len() > MAX_HERO_RECORDS {
        return Err(RaidPersistError::TooManyEntries {
            field: "hero_records",
            count: snapshot.hero_records.len(),
        });
    }
    let mut seen_heroes = Vec::with_capacity(snapshot.hero_records.len());
    for rec in &snapshot.hero_records {
        if seen_heroes.contains(&rec.player_id) {
            return Err(RaidPersistError::DuplicatePlayerId(rec.player_id));
        }
        seen_heroes.push(rec.player_id);
        if !(MIN_OMEN_LEVEL..=MAX_OMEN_LEVEL).contains(&rec.reward.level) {
            return Err(RaidPersistError::InvalidRewardLevel(rec.reward.level));
        }
        if rec.reward.discount_bps > MAX_DISCOUNT_BPS {
            return Err(RaidPersistError::InvalidDiscountBps(
                rec.reward.discount_bps,
            ));
        }
        if rec.remaining_ticks > rec.reward.duration_ticks {
            return Err(RaidPersistError::InvalidHeroRemainingTicks);
        }
    }
    Ok(())
}

fn validate_state(state: &VillageRaidState) -> Result<(), RaidPersistError> {
    if !(MIN_OMEN_LEVEL..=MAX_OMEN_LEVEL).contains(&state.omen_level) {
        return Err(RaidPersistError::InvalidOmenLevel(state.omen_level));
    }
    let expected_waves = total_waves_for_omen(state.omen_level);
    if state.total_waves != expected_waves
        || state.current_wave == 0
        || state.current_wave > state.total_waves
    {
        return Err(RaidPersistError::InvalidWaveBounds {
            current: state.current_wave,
            total: state.total_waves,
        });
    }
    let max_kills = (1..=state.current_wave).fold(0u64, |acc, w| {
        let wave_enemies = wave_spec_for(state.omen_level, w)
            .map(|s| s.total_enemies())
            .unwrap_or(0);
        acc.saturating_add(u64::from(wave_enemies))
    });
    if u64::from(state.total_kills) > max_kills {
        return Err(RaidPersistError::InvalidKillCount);
    }
    match state.phase {
        RaidPhase::Preparing {
            prepare_remaining_ticks,
        } if prepare_remaining_ticks > state.prepare_ticks_per_wave => {
            return Err(RaidPersistError::InvalidPhase);
        }
        RaidPhase::Active {
            wave_total_enemies,
            enemies_remaining,
        } => {
            let expected = wave_spec_for(state.omen_level, state.current_wave)
                .map(|s| s.total_enemies())
                .unwrap_or(0);
            if wave_total_enemies != expected || enemies_remaining > wave_total_enemies {
                return Err(RaidPersistError::InvalidPhase);
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn encode_state(out: &mut Vec<u8>, state: &VillageRaidState) {
    out.push(state.omen_level);
    for coord in state.village_center {
        out.extend_from_slice(&coord.to_le_bytes());
    }
    out.extend_from_slice(&state.village_radius.to_le_bytes());
    out.push(state.current_wave);
    out.push(state.total_waves);
    match state.phase {
        RaidPhase::Preparing {
            prepare_remaining_ticks,
        } => {
            out.push(PHASE_PREPARING);
            out.extend_from_slice(&prepare_remaining_ticks.to_le_bytes());
        }
        RaidPhase::Active {
            wave_total_enemies,
            enemies_remaining,
        } => {
            out.push(PHASE_ACTIVE);
            out.extend_from_slice(&wave_total_enemies.to_le_bytes());
            out.extend_from_slice(&enemies_remaining.to_le_bytes());
        }
        RaidPhase::Victory => out.push(PHASE_VICTORY),
        RaidPhase::Defeat => out.push(PHASE_DEFEAT),
        RaidPhase::Expired => out.push(PHASE_EXPIRED),
    }
    out.extend_from_slice(&state.elapsed_ticks.to_le_bytes());
    out.extend_from_slice(&state.timeout_ticks.to_le_bytes());
    out.extend_from_slice(&state.prepare_ticks_per_wave.to_le_bytes());
    out.extend_from_slice(&state.total_kills.to_le_bytes());
}

pub(crate) fn decode_state(r: &mut Reader<'_>) -> Result<VillageRaidState, RaidPersistError> {
    let omen_level = r.u8()?;
    let village_center = [r.coord()?, r.coord()?, r.coord()?];
    let village_radius = r.u64()?;
    let current_wave = r.u8()?;
    let total_waves = r.u8()?;
    let phase = match r.u8()? {
        PHASE_PREPARING => RaidPhase::Preparing {
            prepare_remaining_ticks: r.u32()?,
        },
        PHASE_ACTIVE => RaidPhase::Active {
            wave_total_enemies: r.u32()?,
            enemies_remaining: r.u32()?,
        },
        PHASE_VICTORY => RaidPhase::Victory,
        PHASE_DEFEAT => RaidPhase::Defeat,
        PHASE_EXPIRED => RaidPhase::Expired,
        _ => return Err(RaidPersistError::InvalidTag("phase")),
    };
    Ok(VillageRaidState {
        omen_level,
        village_center,
        village_radius,
        current_wave,
        total_waves,
        phase,
        elapsed_ticks: r.u64()?,
        timeout_ticks: r.u64()?,
        prepare_ticks_per_wave: r.u32()?,
        total_kills: r.u32()?,
    })
}
