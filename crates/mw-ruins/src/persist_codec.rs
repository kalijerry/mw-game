//! 通用刷怪笼、试炼刷怪笼、宝库账本与考古刷掘进度的确定性存档编解码与版本校验。
//!
//! 编码前对各集合按 64 位 [`BlockPos`] 排序，保证相同状态在任意插入顺序下产出完全一致的字节流。

use crate::archaeology::{ArchaeologySiteState, SiteStatus, SuspiciousMaterial};
use crate::persist_trial_codec::{
    decode_trial_spawner, decode_vault_ledger, encode_trial_spawner, encode_vault_ledger,
};
use crate::persist_wire::{
    PersistCodecError, WireReader, WireWriter, RUINS_PERSIST_MAGIC, RUINS_PERSIST_VERSION,
};
use crate::spawner::{SpawnerConfig, SpawnerState};
use crate::trial_spawner::{TrialSpawnerState, VaultLedger};

/// 单份遗迹运行时持久化快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuinsPersistSnapshot {
    /// 通用刷怪笼状态列表。
    pub spawners: Vec<SpawnerState>,
    /// 试炼刷怪笼状态列表。
    pub trial_spawners: Vec<TrialSpawnerState>,
    /// 试炼宝库按玩家已领账本列表。
    pub vault_ledgers: Vec<VaultLedger>,
    /// 可疑方块考古刷掘进度列表。
    pub archaeology_sites: Vec<ArchaeologySiteState>,
}

/// 将遗迹运行时快照编码为带魔数与版本号的确定性字节流。
pub fn encode_ruins_snapshot(
    snapshot: &RuinsPersistSnapshot,
) -> Result<Vec<u8>, PersistCodecError> {
    let mut w = WireWriter::new();
    w.write_bytes(&RUINS_PERSIST_MAGIC);
    w.write_u16(RUINS_PERSIST_VERSION);

    let mut spawners: Vec<&SpawnerState> = snapshot.spawners.iter().collect();
    spawners.sort_by(|a, b| {
        (a.pos, &a.config.entity_kind, a.seed, a.spawn_index).cmp(&(
            b.pos,
            &b.config.entity_kind,
            b.seed,
            b.spawn_index,
        ))
    });
    w.write_count(spawners.len(), "spawners")?;
    for s in spawners {
        encode_spawner(&mut w, s)?;
    }

    let mut trials: Vec<&TrialSpawnerState> = snapshot.trial_spawners.iter().collect();
    trials.sort_by_key(|t| t.pos);
    w.write_count(trials.len(), "trial_spawners")?;
    for t in trials {
        encode_trial_spawner(&mut w, t)?;
    }

    let mut vaults: Vec<&VaultLedger> = snapshot.vault_ledgers.iter().collect();
    vaults.sort_by_key(|v| v.pos);
    w.write_count(vaults.len(), "vault_ledgers")?;
    for v in vaults {
        encode_vault_ledger(&mut w, v)?;
    }

    let mut sites: Vec<&ArchaeologySiteState> = snapshot.archaeology_sites.iter().collect();
    sites.sort_by_key(|s| s.pos);
    w.write_count(sites.len(), "archaeology_sites")?;
    for site in sites {
        encode_archaeology_site(&mut w, site)?;
    }

    Ok(w.finish())
}

/// 解码并校验遗迹运行时快照；拒绝错误魔数、不支持版本、截断与尾部多余字节。
pub fn decode_ruins_snapshot(bytes: &[u8]) -> Result<RuinsPersistSnapshot, PersistCodecError> {
    let mut r = WireReader::new(bytes);
    let magic = r.read_array::<4>("magic")?;
    if magic != RUINS_PERSIST_MAGIC {
        return Err(PersistCodecError::InvalidMagic);
    }
    let version = r.read_u16("version")?;
    if version != RUINS_PERSIST_VERSION {
        return Err(PersistCodecError::UnsupportedVersion {
            found: version,
            expected: RUINS_PERSIST_VERSION,
        });
    }

    let spawner_count = r.read_count("spawners")?;
    let mut spawners = Vec::with_capacity(spawner_count);
    for _ in 0..spawner_count {
        spawners.push(decode_spawner(&mut r)?);
    }

    let trial_count = r.read_count("trial_spawners")?;
    let mut trial_spawners = Vec::with_capacity(trial_count);
    for _ in 0..trial_count {
        trial_spawners.push(decode_trial_spawner(&mut r)?);
    }

    let vault_count = r.read_count("vault_ledgers")?;
    let mut vault_ledgers = Vec::with_capacity(vault_count);
    for _ in 0..vault_count {
        vault_ledgers.push(decode_vault_ledger(&mut r)?);
    }

    let site_count = r.read_count("archaeology_sites")?;
    let mut archaeology_sites = Vec::with_capacity(site_count);
    for _ in 0..site_count {
        archaeology_sites.push(decode_archaeology_site(&mut r)?);
    }

    let remaining = r.remaining();
    if remaining != 0 {
        return Err(PersistCodecError::TrailingBytes { count: remaining });
    }

    Ok(RuinsPersistSnapshot {
        spawners,
        trial_spawners,
        vault_ledgers,
        archaeology_sites,
    })
}

fn encode_spawner(w: &mut WireWriter, s: &SpawnerState) -> Result<(), PersistCodecError> {
    if s.config.activation_radius < 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "spawner.activation_radius",
        });
    }
    if s.config.spawn_range < 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "spawner.spawn_range",
        });
    }
    if s.config.max_delay_ticks < s.config.min_delay_ticks {
        return Err(PersistCodecError::InvalidValue {
            field: "spawner.max_delay_ticks",
        });
    }
    w.write_pos(s.pos);
    w.write_str(&s.config.entity_kind, "spawner.entity_kind")?;
    w.write_coord(s.config.activation_radius);
    w.write_u64(s.config.min_delay_ticks);
    w.write_u64(s.config.max_delay_ticks);
    w.write_u32(s.config.spawn_count);
    w.write_u32(s.config.max_nearby_entities);
    w.write_u8(s.config.max_light_level);
    w.write_coord(s.config.spawn_range);
    w.write_bool(s.config.silk_touch_harvestable);
    w.write_u64(s.delay_ticks);
    w.write_u64(s.spawn_index);
    w.write_i64(s.seed);
    Ok(())
}

fn decode_spawner(r: &mut WireReader<'_>) -> Result<SpawnerState, PersistCodecError> {
    let pos = r.read_pos("spawner.pos")?;
    let entity_kind = r.read_str("spawner.entity_kind")?;
    let activation_radius = r.read_coord("spawner.activation_radius")?;
    if activation_radius < 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "spawner.activation_radius",
        });
    }
    let min_delay_ticks = r.read_u64("spawner.min_delay_ticks")?;
    let max_delay_ticks = r.read_u64("spawner.max_delay_ticks")?;
    if max_delay_ticks < min_delay_ticks {
        return Err(PersistCodecError::InvalidValue {
            field: "spawner.max_delay_ticks",
        });
    }
    let spawn_count = r.read_u32("spawner.spawn_count")?;
    let max_nearby_entities = r.read_u32("spawner.max_nearby_entities")?;
    let max_light_level = r.read_u8("spawner.max_light_level")?;
    let spawn_range = r.read_coord("spawner.spawn_range")?;
    if spawn_range < 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "spawner.spawn_range",
        });
    }
    let silk_touch_harvestable = r.read_bool("spawner.silk_touch_harvestable")?;
    let delay_ticks = r.read_u64("spawner.delay_ticks")?;
    let spawn_index = r.read_u64("spawner.spawn_index")?;
    let seed = r.read_i64("spawner.seed")?;

    Ok(SpawnerState {
        pos,
        config: SpawnerConfig {
            entity_kind,
            activation_radius,
            min_delay_ticks,
            max_delay_ticks,
            spawn_count,
            max_nearby_entities,
            max_light_level,
            spawn_range,
            silk_touch_harvestable,
        },
        delay_ticks,
        spawn_index,
        seed,
    })
}

fn encode_archaeology_site(
    w: &mut WireWriter,
    s: &ArchaeologySiteState,
) -> Result<(), PersistCodecError> {
    if s.required_ticks == 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "archaeology.required_ticks",
        });
    }
    if s.progress_ticks > s.required_ticks {
        return Err(PersistCodecError::InvalidValue {
            field: "archaeology.progress_ticks",
        });
    }
    w.write_pos(s.pos);
    w.write_u8(match s.material {
        SuspiciousMaterial::SuspiciousSand => 0,
        SuspiciousMaterial::SuspiciousGravel => 1,
    });
    w.write_i64(s.seed);
    w.write_u32(s.required_ticks);
    w.write_u32(s.progress_ticks);
    w.write_u32(s.idle_decay_per_tick);
    w.write_u8(match s.status {
        SiteStatus::Intact => 0,
        SiteStatus::Unearthed => 1,
        SiteStatus::Shattered => 2,
    });
    Ok(())
}

fn decode_archaeology_site(
    r: &mut WireReader<'_>,
) -> Result<ArchaeologySiteState, PersistCodecError> {
    let pos = r.read_pos("archaeology.pos")?;
    let material = match r.read_u8("archaeology.material")? {
        0 => SuspiciousMaterial::SuspiciousSand,
        1 => SuspiciousMaterial::SuspiciousGravel,
        value => {
            return Err(PersistCodecError::InvalidTag {
                field: "archaeology.material",
                value,
            });
        }
    };
    let seed = r.read_i64("archaeology.seed")?;
    let required_ticks = r.read_u32("archaeology.required_ticks")?;
    if required_ticks == 0 {
        return Err(PersistCodecError::InvalidValue {
            field: "archaeology.required_ticks",
        });
    }
    let progress_ticks = r.read_u32("archaeology.progress_ticks")?;
    if progress_ticks > required_ticks {
        return Err(PersistCodecError::InvalidValue {
            field: "archaeology.progress_ticks",
        });
    }
    let idle_decay_per_tick = r.read_u32("archaeology.idle_decay_per_tick")?;
    let status = match r.read_u8("archaeology.status")? {
        0 => SiteStatus::Intact,
        1 => SiteStatus::Unearthed,
        2 => SiteStatus::Shattered,
        value => {
            return Err(PersistCodecError::InvalidTag {
                field: "archaeology.status",
                value,
            });
        }
    };
    Ok(ArchaeologySiteState {
        pos,
        material,
        seed,
        required_ticks,
        progress_ticks,
        idle_decay_per_tick,
        status,
    })
}
