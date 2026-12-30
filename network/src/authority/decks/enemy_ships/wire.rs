//! 敌舰域的紧凑编解码：按座圈坐标存炮塔发数，完整保留已触发扇区、弹药与舰长记忆。

use super::{EnemyShip, EnemyShips};
use mw_coord::Coord;
use mw_enemy_ship::{Captain, Fall, Memory, Phase, Profile, Skill, Style, Telegraph};
use mw_gunnery::WorldPoint;
use mw_save::{Reader, Writer};
use mw_space_store::SpaceKey;
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 2;
const MAX_SHIPS: usize = 256;
// 旧档中海域表截断时，仍在场的敌舰可能带有表外海域，读回时保留这些记录。
const MAX_SAVED_SECTORS: usize = MAX_SECTORS + MAX_SHIPS;
pub(super) const MAX_SECTORS: usize = 16_384;
const MAX_SHOTS: usize = 256;
const MAX_FALLS: usize = 256;

const PHASES: [Phase; 5] = [
    Phase::Patrol,
    Phase::Approach,
    Phase::Engage,
    Phase::Withdraw,
    Phase::Abandon,
];
const SKILLS: [Skill; 3] = [Skill::Recruit, Skill::Regular, Skill::Veteran];
const STYLES: [Style; 3] = [Style::Line, Style::Charger, Style::Skirmisher];
const TELEGRAPHS: [Telegraph; 5] = [
    Telegraph::Astern,
    Telegraph::Stop,
    Telegraph::Slow,
    Telegraph::Half,
    Telegraph::Full,
];

fn enc_enum<T: PartialEq>(table: &[T], v: T) -> u8 {
    table.iter().position(|x| *x == v).unwrap_or(0) as u8
}

fn dec_enum<T: Copy>(table: &[T], v: u8, what: &str) -> Result<T, String> {
    table
        .get(usize::from(v))
        .copied()
        .ok_or_else(|| what.into())
}

fn read_f64(r: &mut Reader<'_>) -> Result<f64, String> {
    let v = f64::from_bits(r.u64()?);
    v.is_finite()
        .then_some(v)
        .ok_or_else(|| "敌舰数值非有限".into())
}

fn read_f32(r: &mut Reader<'_>) -> Result<f32, String> {
    let v = f32::from_bits(r.u32()?);
    v.is_finite()
        .then_some(v)
        .ok_or_else(|| "敌舰舵角非有限".into())
}

fn read_flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("敌舰标志无效".into()),
    }
}

fn write_world_point(w: &mut Writer, pt: WorldPoint) {
    w.coords(pt.cell);
    for v in pt.off {
        w.u64(v.to_bits());
    }
}

fn read_world_point(r: &mut Reader<'_>) -> Result<WorldPoint, String> {
    let cell = r.coords()?;
    Ok(WorldPoint {
        cell,
        off: [read_f64(r)?, read_f64(r)?, read_f64(r)?],
    })
}

pub(super) fn encode(state: &EnemyShips) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(VERSION).u32(state.seen_sectors.len() as u32);
    for &(sx, sz) in &state.seen_sectors {
        w.coords([sx, 0, sz]);
    }
    w.u64(state.next_check_ms)
        .u32(state.ships.len().min(MAX_SHIPS) as u32);
    for (&key, s) in state.ships.iter().take(MAX_SHIPS) {
        w.u32(key.0)
            .str(&s.blueprint)
            .u8(s.tier)
            .u8(u8::from(s.encounter_sector.is_some()));
        if let Some((sx, sz)) = s.encounter_sector {
            w.coords([sx, 0, sz]);
        }
        w.u64(s.captain.seed)
            .u8(enc_enum(&SKILLS, s.captain.profile.skill))
            .u8(enc_enum(&STYLES, s.captain.profile.style))
            .u8(u8::from(s.abandoned))
            .u8(enc_enum(&TELEGRAPHS, s.telegraph))
            .u32(s.rudder.to_bits());
        for a in s.ammo {
            w.u64(a);
        }
        let m = &s.captain.memory;
        w.u64(m.due_ms)
            .u8(enc_enum(&PHASES, m.phase))
            .u64(m.side.to_bits())
            .u64(m.bias[0].to_bits())
            .u64(m.bias[1].to_bits())
            .u64(m.correction[0].to_bits())
            .u64(m.correction[1].to_bits())
            .u64(m.engagements)
            .u64(m.jinks)
            .u8(u8::from(m.target_velocity.is_some()));
        if let Some(vel) = m.target_velocity {
            for v in vel {
                w.u64(v.to_bits());
            }
        }
        w.u8(u8::from(m.salvo_since.is_some()));
        if let Some(since) = m.salvo_since {
            w.u64(since);
        }
        w.u32(s.ring_shots.len().min(MAX_SHOTS) as u32);
        for (&ring, &shots) in s.ring_shots.iter().take(MAX_SHOTS) {
            w.coords(ring).u32(shots);
        }
        w.u32(s.falls.len().min(MAX_FALLS) as u32);
        for fall in s.falls.iter().take(MAX_FALLS) {
            write_world_point(&mut w, fall.at);
            w.u8(u8::from(fall.hit));
        }
    }
    w.u32(state.pending_salvage.len() as u32);
    for wreck in state.pending_salvage.values() {
        wreck.write(&mut w);
    }
    w.finish()
}

pub(super) fn decode(bytes: &[u8]) -> Result<EnemyShips, String> {
    let mut r = Reader::new(bytes);
    let version = r.u8()?;
    if !matches!(version, 1 | VERSION) {
        return Err("敌舰存档版本不支持".into());
    }
    let n_sectors = r.u32()? as usize;
    let max_sectors = if version == 1 {
        MAX_SECTORS
    } else {
        MAX_SAVED_SECTORS
    };
    if n_sectors > max_sectors {
        return Err("敌舰海域记录过多".into());
    }
    let mut seen_sectors = BTreeSet::<(Coord, Coord)>::new();
    for _ in 0..n_sectors {
        let [sx, _, sz] = r.coords()?;
        seen_sectors.insert((sx, sz));
    }
    let next_check_ms = r.u64()?;
    let n_ships = r.u32()? as usize;
    if n_ships > MAX_SHIPS {
        return Err("敌舰数量超限".into());
    }
    let mut ships = BTreeMap::new();
    for _ in 0..n_ships {
        let (key, ship) = decode_ship(&mut r)?;
        ships.insert(key, ship);
    }
    let mut pending_salvage = BTreeMap::new();
    if version == VERSION {
        let count = r.u32()? as usize;
        if count > MAX_SAVED_SECTORS {
            return Err("敌舰待打捞记录过多".into());
        }
        for _ in 0..count {
            let wreck = super::salvage::Wreck::read(&mut r)?;
            if pending_salvage.insert(wreck.sector, wreck).is_some() {
                return Err("敌舰打捞海域重复".into());
            }
        }
    }
    if !r.is_empty() {
        return Err("敌舰存档结尾有多余字节".into());
    }
    let mut reserved: BTreeSet<_> = pending_salvage.keys().copied().collect();
    for ship in ships.values_mut() {
        if let Some(sector) = ship.encounter_sector {
            if !reserved.insert(sector) {
                ship.encounter_sector = None;
            }
        }
    }
    seen_sectors.extend(reserved);
    if seen_sectors.len() > MAX_SAVED_SECTORS {
        return Err("敌舰合并后的海域记录过多".into());
    }
    Ok(EnemyShips {
        ships,
        seen_sectors,
        next_check_ms,
        pending_salvage,
    })
}

fn decode_ship(r: &mut Reader<'_>) -> Result<(SpaceKey, EnemyShip), String> {
    let key = SpaceKey(r.u32()?);
    let blueprint = r.str()?.to_owned();
    if super::blueprints::lookup(&blueprint).is_none() {
        return Err(format!("未知敌舰蓝图：{blueprint}"));
    }
    let tier = r.u8()?;
    let encounter_sector = if read_flag(r)? {
        let [sx, _, sz] = r.coords()?;
        Some((sx, sz))
    } else {
        None
    };
    let seed = r.u64()?;
    let skill = dec_enum(&SKILLS, r.u8()?, "敌舰难度无效")?;
    let style = dec_enum(&STYLES, r.u8()?, "敌舰打法无效")?;
    let abandoned = read_flag(r)?;
    let telegraph = dec_enum(&TELEGRAPHS, r.u8()?, "敌舰车钟无效")?;
    let rudder = read_f32(r)?.clamp(-1.0, 1.0);
    let ammo = [r.u64()?, r.u64()?, r.u64()?, r.u64()?];
    let due_ms = r.u64()?;
    let phase = dec_enum(&PHASES, r.u8()?, "敌舰阶段无效")?;
    let side = read_f64(r)?;
    let bias = [read_f64(r)?, read_f64(r)?];
    let correction = [read_f64(r)?, read_f64(r)?];
    let engagements = r.u64()?;
    let jinks = r.u64()?;
    let target_velocity = if read_flag(r)? {
        Some([read_f64(r)?, read_f64(r)?, read_f64(r)?])
    } else {
        None
    };
    let salvo_since = if read_flag(r)? { Some(r.u64()?) } else { None };
    let n_shots = r.u32()? as usize;
    if n_shots > MAX_SHOTS {
        return Err("敌舰炮位计数过多".into());
    }
    let mut ring_shots = BTreeMap::new();
    for _ in 0..n_shots {
        ring_shots.insert(r.coords()?, r.u32()?);
    }
    let n_falls = r.u32()? as usize;
    if n_falls > MAX_FALLS {
        return Err("敌舰落点缓冲过多".into());
    }
    let mut falls = Vec::with_capacity(n_falls);
    for _ in 0..n_falls {
        falls.push(Fall {
            at: read_world_point(r)?,
            hit: read_flag(r)?,
        });
    }
    Ok((
        key,
        EnemyShip {
            blueprint,
            tier,
            encounter_sector,
            captain: Captain {
                seed,
                profile: Profile { skill, style },
                memory: Memory {
                    due_ms,
                    phase,
                    side,
                    bias,
                    correction,
                    engagements,
                    jinks,
                    target_velocity,
                    shots: BTreeMap::new(),
                    salvo_since,
                },
            },
            abandoned,
            telegraph,
            rudder,
            ammo,
            ring_shots,
            falls,
            ammo_loaded: false,
            shots_hydrated: false,
        },
    ))
}
