//! 坐骑与载具快照的业务不变量校验。

use super::{
    MountSnapshotRecord, MountValidationError, ShellSnapshot, TameProfile, VesselSnapshot,
};
use crate::sky_aqua_mount::{
    SkyGliderState, GLIDER_SEAT_CAP, SHELL_DASH_CHARGE_MS, SHELL_DASH_COOLDOWN_MS,
};
use crate::vessel_roster::{CaravanRoster, CARAVAN_MAX_FOLLOWERS, CHEST_VESSEL_SLOTS};

/// 校验坐骑或载具快照记录的业务不变量。
pub fn validate_mount_snapshot(rec: &MountSnapshotRecord) -> Result<(), MountValidationError> {
    match rec {
        MountSnapshotRecord::Vessel(v) => validate_vessel(v),
        MountSnapshotRecord::TamedMount(t) => validate_tame(t),
        MountSnapshotRecord::SkyGlider(g) => validate_glider(g),
        MountSnapshotRecord::TideShell(s) => validate_shell(s),
        MountSnapshotRecord::Caravan(c) => validate_caravan(c),
    }
}

fn check_unique(ids: &[u64]) -> Result<(), MountValidationError> {
    for (i, &id) in ids.iter().enumerate() {
        if ids[i + 1..].contains(&id) {
            return Err(MountValidationError::DuplicateOccupant(id));
        }
    }
    Ok(())
}

fn validate_vessel(v: &VesselSnapshot) -> Result<(), MountValidationError> {
    let cap = v.roster.kind.cargo_slots();
    if v.occupied_cargo_slots as usize > cap || cap > CHEST_VESSEL_SLOTS {
        return Err(MountValidationError::CargoTooLarge(
            v.occupied_cargo_slots as usize,
        ));
    }
    if let Some((pid, role)) = v.roster.passenger {
        if !v.roster.kind.can_carry_role(role) {
            return Err(MountValidationError::RoleNotAllowed(role));
        }
        if v.roster.pilot == Some(pid) {
            return Err(MountValidationError::DuplicateOccupant(pid));
        }
    }
    Ok(())
}

fn validate_tame(t: &TameProfile) -> Result<(), MountValidationError> {
    if !t.tamed && t.owner_id.is_some() {
        return Err(MountValidationError::InvalidTameOwner);
    }
    if let Some(tr) = t.steed_traits {
        if !(15..=30).contains(&tr.max_hp) {
            return Err(MountValidationError::SteedHpOutOfRange(tr.max_hp));
        }
        if !(4_500..=14_500).contains(&tr.speed_milli) {
            return Err(MountValidationError::SteedSpeedOutOfRange(tr.speed_milli));
        }
        if !(4_000..=10_000).contains(&tr.jump_milli) {
            return Err(MountValidationError::SteedJumpOutOfRange(tr.jump_milli));
        }
    }
    if let Some(pb) = t.pack_beast {
        if !(1..=5).contains(&pb.strength) {
            return Err(MountValidationError::PackStrengthOutOfRange(pb.strength));
        }
    }
    if t.riders.len() > t.species.spec().max_riders as usize {
        return Err(MountValidationError::TooManyRiders(t.riders.len()));
    }
    check_unique(&t.riders)
}

fn validate_glider(g: &SkyGliderState) -> Result<(), MountValidationError> {
    if g.harness.is_none() && !g.riders.is_empty() {
        return Err(MountValidationError::GliderRiderWithoutHarness);
    }
    if g.riders.len() > GLIDER_SEAT_CAP {
        return Err(MountValidationError::TooManyRiders(g.riders.len()));
    }
    check_unique(&g.riders)
}

fn validate_shell(s: &ShellSnapshot) -> Result<(), MountValidationError> {
    if s.oxygen_ms > s.oxygen_max_ms {
        return Err(MountValidationError::OxygenExceedsMax {
            current_ms: s.oxygen_ms,
            max_ms: s.oxygen_max_ms,
        });
    }
    if s.state.charge_ms > SHELL_DASH_CHARGE_MS {
        return Err(MountValidationError::ChargeExceedsMax(s.state.charge_ms));
    }
    if s.state.cooldown_ms > SHELL_DASH_COOLDOWN_MS {
        return Err(MountValidationError::CooldownExceedsMax(
            s.state.cooldown_ms,
        ));
    }
    Ok(())
}

fn validate_caravan(c: &CaravanRoster) -> Result<(), MountValidationError> {
    if c.followers.len() > CARAVAN_MAX_FOLLOWERS {
        return Err(MountValidationError::TooManyCaravanFollowers(
            c.followers.len(),
        ));
    }
    if c.followers.contains(&c.leader_id) {
        return Err(MountValidationError::CaravanSelfFollow(c.leader_id));
    }
    check_unique(&c.followers)
}
