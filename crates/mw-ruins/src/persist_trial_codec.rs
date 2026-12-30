//! 试炼刷怪笼与宝库按玩家账本的二进制编解码。

use std::collections::BTreeSet;

use crate::persist_wire::{PersistCodecError, WireReader, WireWriter};
use crate::trial_spawner::{
    TrialKeyKind, TrialPhase, TrialSpawnerConfig, TrialSpawnerState, TrialTier, VaultKind,
    VaultLedger,
};

pub(crate) fn encode_trial_spawner(
    w: &mut WireWriter,
    t: &TrialSpawnerState,
) -> Result<(), PersistCodecError> {
    if t.config.activation_radius < 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "trial.activation_radius",
        });
    }
    w.write_pos(t.pos);
    w.write_u8(match t.tier {
        TrialTier::Standard => 0,
        TrialTier::Ominous => 1,
    });
    w.write_coord(t.config.activation_radius);
    w.write_u32(t.config.base_waves);
    w.write_u32(t.config.base_mobs_per_wave);
    w.write_u32(t.config.extra_mobs_per_player);
    w.write_u64(t.config.cooldown_ticks);
    match t.phase {
        TrialPhase::WaitingForPlayers => w.write_u8(0),
        TrialPhase::Active {
            current_wave,
            total_waves,
            remaining_in_wave,
        } => {
            if current_wave == 0 || current_wave > total_waves {
                return Err(PersistCodecError::InvalidValue {
                    field: "trial.phase.wave",
                });
            }
            w.write_u8(1);
            w.write_u32(current_wave);
            w.write_u32(total_waves);
            w.write_u32(remaining_in_wave);
        }
        TrialPhase::Rewarding {
            keys_to_eject,
            key_kind,
        } => {
            w.write_u8(2);
            w.write_u32(keys_to_eject);
            w.write_u8(encode_key_kind(key_kind));
        }
        TrialPhase::Cooldown { remaining_ticks } => {
            w.write_u8(3);
            w.write_u64(remaining_ticks);
        }
    }
    w.write_count(t.participants.len(), "trial.participants")?;
    for &id in &t.participants {
        w.write_u64(id);
    }
    Ok(())
}

pub(crate) fn decode_trial_spawner(
    r: &mut WireReader<'_>,
) -> Result<TrialSpawnerState, PersistCodecError> {
    let pos = r.read_pos("trial.pos")?;
    let tier = match r.read_u8("trial.tier")? {
        0 => TrialTier::Standard,
        1 => TrialTier::Ominous,
        value => {
            return Err(PersistCodecError::InvalidTag {
                field: "trial.tier",
                value,
            });
        }
    };
    let activation_radius = r.read_coord("trial.activation_radius")?;
    if activation_radius < 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "trial.activation_radius",
        });
    }
    let config = TrialSpawnerConfig {
        activation_radius,
        base_waves: r.read_u32("trial.base_waves")?,
        base_mobs_per_wave: r.read_u32("trial.base_mobs_per_wave")?,
        extra_mobs_per_player: r.read_u32("trial.extra_mobs_per_player")?,
        cooldown_ticks: r.read_u64("trial.cooldown_ticks")?,
    };
    let phase = decode_trial_phase(r)?;
    let pcount = r.read_count("trial.participants")?;
    let mut participants = BTreeSet::new();
    for _ in 0..pcount {
        participants.insert(r.read_u64("trial.participant_id")?);
    }
    Ok(TrialSpawnerState {
        pos,
        tier,
        config,
        phase,
        participants,
    })
}

fn decode_trial_phase(r: &mut WireReader<'_>) -> Result<TrialPhase, PersistCodecError> {
    match r.read_u8("trial.phase")? {
        0 => Ok(TrialPhase::WaitingForPlayers),
        1 => {
            let current_wave = r.read_u32("trial.current_wave")?;
            let total_waves = r.read_u32("trial.total_waves")?;
            if current_wave == 0 || current_wave > total_waves {
                return Err(PersistCodecError::InvalidValue {
                    field: "trial.phase.wave",
                });
            }
            Ok(TrialPhase::Active {
                current_wave,
                total_waves,
                remaining_in_wave: r.read_u32("trial.remaining_in_wave")?,
            })
        }
        2 => Ok(TrialPhase::Rewarding {
            keys_to_eject: r.read_u32("trial.keys_to_eject")?,
            key_kind: decode_key_kind(r.read_u8("trial.key_kind")?)?,
        }),
        3 => Ok(TrialPhase::Cooldown {
            remaining_ticks: r.read_u64("trial.remaining_ticks")?,
        }),
        value => Err(PersistCodecError::InvalidTag {
            field: "trial.phase",
            value,
        }),
    }
}

pub(crate) fn encode_vault_ledger(
    w: &mut WireWriter,
    v: &VaultLedger,
) -> Result<(), PersistCodecError> {
    w.write_pos(v.pos);
    w.write_u8(match v.kind {
        VaultKind::Standard => 0,
        VaultKind::Ominous => 1,
    });
    let ids = v.claimed_ids();
    w.write_count(ids.len(), "vault.claimed_ids")?;
    for id in ids {
        w.write_u64(id);
    }
    Ok(())
}

pub(crate) fn decode_vault_ledger(
    r: &mut WireReader<'_>,
) -> Result<VaultLedger, PersistCodecError> {
    let pos = r.read_pos("vault.pos")?;
    let kind = match r.read_u8("vault.kind")? {
        0 => VaultKind::Standard,
        1 => VaultKind::Ominous,
        value => {
            return Err(PersistCodecError::InvalidTag {
                field: "vault.kind",
                value,
            });
        }
    };
    let count = r.read_count("vault.claimed_ids")?;
    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        ids.push(r.read_u64("vault.claimed_id")?);
    }
    Ok(VaultLedger::from_claimed_ids(pos, kind, ids))
}

const fn encode_key_kind(kind: TrialKeyKind) -> u8 {
    match kind {
        TrialKeyKind::TrialKey => 0,
        TrialKeyKind::OminousTrialKey => 1,
    }
}

fn decode_key_kind(value: u8) -> Result<TrialKeyKind, PersistCodecError> {
    match value {
        0 => Ok(TrialKeyKind::TrialKey),
        1 => Ok(TrialKeyKind::OminousTrialKey),
        _ => Err(PersistCodecError::InvalidTag {
            field: "trial.key_kind",
            value,
        }),
    }
}
