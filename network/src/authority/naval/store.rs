//! 船体交给附着空间。遭遇只按编号认船，炮位按局部座圈认，不保存临时炮号。
use super::{profile, Battle, Record, Voyage};
use anyhow::{anyhow, Result};
use mw_enemy_ship::{Captain, Memory, Phase};
use mw_save::{Reader, StateStore, Writer};
use mw_session::PlayerId;
use mw_space_store::SpaceKey;
use std::collections::{BTreeMap, BTreeSet};

const DOMAIN: &str = "sea-voyage";
const PHASES: [Phase; 5] = [
    Phase::Patrol,
    Phase::Approach,
    Phase::Engage,
    Phase::Withdraw,
    Phase::Abandon,
];

impl Voyage {
    pub(in crate::authority) fn load(store: &mut dyn StateStore) -> Result<Self> {
        let Some(bytes) = store.read_state(DOMAIN)? else {
            return Ok(Self::default());
        };
        Self::decode(&bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))
    }

    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if !self.records.is_empty() {
            store.write_state(DOMAIN, &self.encode())?;
        }
        Ok(())
    }

    pub(in crate::authority) fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(1).u32(self.records.len() as u32);
        for (player, r) in &self.records {
            w.u64(player.0)
                .u32(r.victories)
                .u32(r.losses)
                .u64(r.resume)
                .u8(u8::from(r.battle.is_some()));
            let Some(b) = &r.battle else { continue };
            w.u32(b.ship.0)
                .u32(b.foe.0)
                .u32(b.ammo)
                .u64(b.captain.seed)
                .u64(b.last_contact);
            let m = &b.captain.memory;
            w.u64(m.due_ms).u8(PHASES
                .iter()
                .position(|&p| p == m.phase)
                .expect("已登记交战阶段") as u8);
            for v in [
                m.side,
                m.bias[0],
                m.bias[1],
                m.correction[0],
                m.correction[1],
            ] {
                w.u64(v.to_bits());
            }
            w.u64(m.engagements)
                .u64(m.jinks)
                .u8(u8::from(m.target_velocity.is_some()));
            if let Some(velocity) = m.target_velocity {
                for v in velocity {
                    w.u64(v.to_bits());
                }
            }
            w.u8(u8::from(m.salvo_since.is_some()));
            if let Some(t) = m.salvo_since {
                w.u64(t);
            }
            w.u32(b.shots.len() as u32);
            for (pos, shots) in &b.shots {
                w.coords(*pos).u32(*shots);
            }
        }
        w.finish()
    }

    pub(in crate::authority) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != 1 {
            return Err("不认识的遭遇版本".into());
        }
        let mut seen = BTreeSet::new();
        let mut voyage = Voyage::default();
        for _ in 0..r.u32()? {
            let player = PlayerId(r.u64()?);
            let mut record = Record {
                victories: r.u32()?,
                losses: r.u32()?,
                resume: r.u64()?,
                battle: None,
            };
            if flag(&mut r)? {
                let b = battle(&mut r, record.victories)?;
                if !seen.insert(b.ship) || !seen.insert(b.foe) {
                    return Err("船只重复参战".into());
                }
                record.battle = Some(b);
            }
            if voyage.records.insert(player, record).is_some() {
                return Err("重复的航海记录".into());
            }
        }
        if !r.is_empty() {
            return Err("航海记录末尾多出数据".into());
        }
        Ok(voyage)
    }
}

fn flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("无效的遭遇标记".into()),
    }
}

fn number(r: &mut Reader<'_>) -> Result<f64, String> {
    let v = f64::from_bits(r.u64()?);
    v.is_finite()
        .then_some(v)
        .ok_or_else(|| "无效的航海读数".into())
}

fn battle(r: &mut Reader<'_>, wins: u32) -> Result<Battle, String> {
    let ship = SpaceKey(r.u32()?);
    let foe = SpaceKey(r.u32()?);
    let ammo = r.u32()?;
    if ammo > 48 {
        return Err("敌舰弹药超量".into());
    }
    let seed = r.u64()?;
    let last_contact = r.u64()?;
    let memory = Memory {
        due_ms: r.u64()?,
        phase: *PHASES.get(usize::from(r.u8()?)).ok_or("无效的交战阶段")?,
        side: number(r)?,
        bias: [number(r)?, number(r)?],
        correction: [number(r)?, number(r)?],
        engagements: r.u64()?,
        jinks: r.u64()?,
        target_velocity: if flag(r)? {
            Some([number(r)?, number(r)?, number(r)?])
        } else {
            None
        },
        salvo_since: if flag(r)? { Some(r.u64()?) } else { None },
        shots: BTreeMap::new(),
    };
    let mut shots = BTreeMap::new();
    for _ in 0..r.u32()? {
        if shots.insert(r.coords()?, r.u32()?).is_some() {
            return Err("重复的炮位".into());
        }
    }
    Ok(Battle {
        ship,
        foe,
        ammo,
        last_contact,
        captain: Captain {
            seed,
            profile: profile(wins),
            memory,
        },
        shots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle_at_sea() -> Voyage {
        let mut captain = Captain::new(87, profile(2));
        captain.memory.phase = Phase::Engage;
        captain.memory.due_ms = 12_500;
        captain.memory.target_velocity = Some([1.5, 0.0, -2.0]);
        captain.memory.salvo_since = Some(11_500);
        captain.memory.correction = [5.25, -13.5];
        let record = Record {
            victories: 2,
            losses: 1,
            resume: 0,
            battle: Some(Battle {
                ship: SpaceKey(3),
                foe: SpaceKey(8),
                ammo: 42,
                captain,
                last_contact: 12_000,
                shots: BTreeMap::from([([0, 0, -4], 6)]),
            }),
        };
        Voyage {
            records: BTreeMap::from([(PlayerId(7), record)]),
            ..Voyage::default()
        }
    }

    #[test]
    fn restored_captain_keeps_target_and_reload_history() {
        let voyage = battle_at_sea();
        let bytes = voyage.encode();
        let restored = Voyage::decode(&bytes).unwrap();
        let record = &restored.records[&PlayerId(7)];
        let battle = record.battle.as_ref().unwrap();
        assert!(restored.enemy(SpaceKey(8)));
        assert!(restored.busy(SpaceKey(3)));
        assert_eq!(battle.ammo, 42);
        assert_eq!(battle.shots[&[0, 0, -4]], 6);
        assert_eq!(
            battle.captain,
            voyage.records[&PlayerId(7)]
                .battle
                .as_ref()
                .unwrap()
                .captain
        );
        assert_eq!(restored.encode(), bytes);
    }

    #[test]
    fn duplicate_ships_and_truncated_records_are_rejected() {
        let mut voyage = battle_at_sea();
        let bytes = voyage.encode();
        for end in 0..bytes.len() {
            assert!(Voyage::decode(&bytes[..end]).is_err());
        }
        let mut other = battle_at_sea();
        voyage
            .records
            .insert(PlayerId(9), other.records.remove(&PlayerId(7)).unwrap());
        assert!(Voyage::decode(&voyage.encode()).is_err());
    }
}
