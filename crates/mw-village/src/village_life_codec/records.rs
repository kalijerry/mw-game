//! 村民条目与傀儡守护记录的二进制编解码实现。

use crate::pricing::RESTOCKS_PER_DAY;
use crate::resident::Profession;
use crate::village_styles::{VillageStyle, WorkstationKind};
use crate::villager_life::{LifeRecord, RestockTracker};

use super::wire::{LifeCodecError, Reader, Writer};
use super::{GolemKind, GolemRecord, VillagerLifeEntry};

pub(crate) fn check_strict_order(
    field: &'static str,
    prev: &mut Option<u64>,
    id: u64,
) -> Result<(), LifeCodecError> {
    if let Some(last) = *prev {
        if id <= last {
            return Err(LifeCodecError::UnsortedOrDuplicateId { field, id });
        }
    }
    *prev = Some(id);
    Ok(())
}

pub(crate) fn style_tag(style: VillageStyle) -> u8 {
    style as u8
}

pub(crate) fn decode_style(tag: u8) -> Result<VillageStyle, LifeCodecError> {
    VillageStyle::ALL
        .get(tag as usize)
        .copied()
        .ok_or(LifeCodecError::InvalidTag {
            field: "style",
            value: tag,
        })
}

pub(crate) fn encode_villager(w: &mut Writer, entry: &VillagerLifeEntry) {
    let rec = &entry.record;
    w.u64(rec.id);
    w.bool(rec.is_child);
    match rec.profession {
        None => w.u8(0),
        Some(p) => {
            w.u8(1);
            w.u8(p as u8);
        }
    }
    w.u32(rec.xp);
    w.opt_pos(rec.bed);
    match rec.workstation {
        None => w.u8(0),
        Some((pos, kind)) => {
            w.u8(1);
            w.pos(pos);
            w.u8(kind as u8);
        }
    }
    w.u32(rec.food_points);
    w.u64(rec.restock.day);
    w.u8(rec.restock.used_today);
    w.u8(match rec.restock.last_slot {
        None => 0,
        Some(slot) => slot.saturating_add(1),
    });
    w.opt_u64(entry.breed_cooldown_until_ms);
    w.opt_u64(entry.last_sleep_day);
    w.opt_u64(entry.last_gather_day);
}

pub(crate) fn decode_villager(r: &mut Reader<'_>) -> Result<VillagerLifeEntry, LifeCodecError> {
    let id = r.u64()?;
    let is_child = r.bool("is_child")?;
    let profession =
        match r.u8()? {
            0 => None,
            1 => {
                let tag = r.u8()?;
                Some(Profession::ALL.get(tag as usize).copied().ok_or(
                    LifeCodecError::InvalidTag {
                        field: "profession",
                        value: tag,
                    },
                )?)
            }
            value => {
                return Err(LifeCodecError::InvalidTag {
                    field: "profession_opt",
                    value,
                });
            }
        };
    let xp = r.u32()?;
    let bed = r.opt_pos("bed")?;
    let workstation = match r.u8()? {
        0 => None,
        1 => {
            let pos = r.pos()?;
            let tag = r.u8()?;
            let kind = WorkstationKind::ALL.get(tag as usize).copied().ok_or(
                LifeCodecError::InvalidTag {
                    field: "workstation",
                    value: tag,
                },
            )?;
            Some((pos, kind))
        }
        value => {
            return Err(LifeCodecError::InvalidTag {
                field: "workstation_opt",
                value,
            });
        }
    };
    let food_points = r.u32()?;
    let day = r.u64()?;
    let used_today = r.u8()?;
    let last_slot = match r.u8()? {
        0 => None,
        1 => Some(0),
        2 => Some(1),
        value => {
            return Err(LifeCodecError::InvalidTag {
                field: "restock_slot",
                value,
            });
        }
    };
    if used_today > RESTOCKS_PER_DAY
        || (used_today == 0 && last_slot.is_some())
        || (used_today > 0 && last_slot.is_none())
    {
        return Err(LifeCodecError::InvalidRestock {
            used_today,
            last_slot,
        });
    }
    let breed_cooldown_until_ms = r.opt_u64("breed_cooldown_until_ms")?;
    let last_sleep_day = r.opt_u64("last_sleep_day")?;
    let last_gather_day = r.opt_u64("last_gather_day")?;
    Ok(VillagerLifeEntry {
        record: LifeRecord {
            id,
            is_child,
            profession,
            xp,
            bed,
            workstation,
            food_points,
            restock: RestockTracker {
                day,
                used_today,
                last_slot,
            },
        },
        breed_cooldown_until_ms,
        last_sleep_day,
        last_gather_day,
    })
}

pub(crate) fn encode_golem(w: &mut Writer, golem: &GolemRecord) {
    w.u64(golem.id);
    w.u8(golem.kind.tag());
    w.pos(golem.home);
    w.u64(golem.spawned_ms);
    w.bool(golem.player_built);
    w.u32(golem.patrol_radius);
    w.u16(golem.hp);
    w.opt_u64(golem.last_engaged_ms);
}

pub(crate) fn decode_golem(r: &mut Reader<'_>) -> Result<GolemRecord, LifeCodecError> {
    let id = r.u64()?;
    let tag = r.u8()?;
    let kind = GolemKind::from_tag(tag).ok_or(LifeCodecError::InvalidTag {
        field: "golem_kind",
        value: tag,
    })?;
    let home = r.pos()?;
    let spawned_ms = r.u64()?;
    let player_built = r.bool("player_built")?;
    let patrol_radius = r.u32()?;
    let hp = r.u16()?;
    let last_engaged_ms = r.opt_u64("last_engaged_ms")?;
    Ok(GolemRecord {
        id,
        kind,
        home,
        spawned_ms,
        player_built,
        patrol_radius,
        hp,
        last_engaged_ms,
    })
}

pub(crate) fn encode_ledger(ledger: &super::VillageLifeLedger) -> Vec<u8> {
    let cap = 64 + ledger.villagers.len() * 96 + ledger.golems.len() * 56;
    let mut w = Writer::with_capacity(cap);
    w.bytes(&super::LIFE_LEDGER_MAGIC);
    w.u8(super::LIFE_LEDGER_VERSION);
    w.u64(ledger.village_id);
    w.u8(style_tag(ledger.style));
    w.opt_pos(ledger.bell_anchor);
    w.opt_u64(ledger.last_iron_golem_spawn_ms);

    w.u32(ledger.villagers.len() as u32);
    for entry in ledger.villagers.values() {
        encode_villager(&mut w, entry);
    }
    w.u32(ledger.golems.len() as u32);
    for golem in ledger.golems.values() {
        encode_golem(&mut w, golem);
    }
    w.finish()
}

pub(crate) fn decode_ledger(bytes: &[u8]) -> Result<super::VillageLifeLedger, LifeCodecError> {
    use std::collections::BTreeMap;

    let mut r = Reader::new(bytes);
    if r.take::<4>()? != super::LIFE_LEDGER_MAGIC {
        return Err(LifeCodecError::BadMagic);
    }
    let version = r.u8()?;
    if version != super::LIFE_LEDGER_VERSION {
        return Err(LifeCodecError::UnsupportedVersion(version));
    }
    let village_id = r.u64()?;
    let style = decode_style(r.u8()?)?;
    let bell_anchor = r.opt_pos("bell_anchor")?;
    let last_iron_golem_spawn_ms = r.opt_u64("last_iron_golem_spawn_ms")?;

    let villager_count = r.count("villagers", super::MAX_VILLAGERS_PER_LEDGER)?;
    let mut villagers = BTreeMap::new();
    let mut prev_v: Option<u64> = None;
    for _ in 0..villager_count {
        let entry = decode_villager(&mut r)?;
        check_strict_order("villagers", &mut prev_v, entry.record.id)?;
        villagers.insert(entry.record.id, entry);
    }

    let golem_count = r.count("golems", super::MAX_GOLEMS_PER_LEDGER)?;
    let mut golems = BTreeMap::new();
    let mut prev_g: Option<u64> = None;
    for _ in 0..golem_count {
        let golem = decode_golem(&mut r)?;
        check_strict_order("golems", &mut prev_g, golem.id)?;
        golems.insert(golem.id, golem);
    }

    let rem = r.remaining();
    if rem != 0 {
        return Err(LifeCodecError::TrailingBytes(rem));
    }
    Ok(super::VillageLifeLedger {
        village_id,
        style,
        bell_anchor,
        last_iron_golem_spawn_ms,
        villagers,
        golems,
    })
}
