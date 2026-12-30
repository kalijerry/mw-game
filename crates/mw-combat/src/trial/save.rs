//! 试炼状态（[`Trial`]）的二进制存档编码与严格校验解码。

use super::{FailReason, Trial, TrialPhase, TrialReward, DEFAULT_WAVES, TRIAL_ENTITY_BASE_ID};
use crate::elite::AFFIXES;
use mw_coord::Coord;
use std::collections::{BTreeMap, BTreeSet};

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Result<Self, String> {
        let mut r = Self(b);
        if r.byte()? != 1 {
            return Err("unknown trial record version".into());
        }
        Ok(r)
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self.0.split_at_checked(N).ok_or("truncated trial record")?;
        self.0 = rest;
        head.try_into().map_err(|_| "invalid size".into())
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.fixed::<1>()?[0])
    }
    fn flag(&mut self) -> Result<bool, String> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("invalid trial flag".into()),
        }
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.fixed()?))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.fixed()?))
    }
    fn coords(&mut self) -> Result<[Coord; 3], String> {
        Ok([
            i64::from_le_bytes(self.fixed()?),
            i64::from_le_bytes(self.fixed()?),
            i64::from_le_bytes(self.fixed()?),
        ])
    }
    fn str(&mut self) -> Result<String, String> {
        let len = self.u32()? as usize;
        let (head, rest) = self.0.split_at_checked(len).ok_or("truncated trial str")?;
        self.0 = rest;
        std::str::from_utf8(head)
            .map(str::to_owned)
            .map_err(|_| "invalid trial utf8".into())
    }
    fn end<T>(self, value: T) -> Result<T, String> {
        if self.0.is_empty() {
            Ok(value)
        } else {
            Err("trailing trial data".into())
        }
    }
}

fn put_u64(b: &mut Vec<u8>, v: u64) {
    b.extend(v.to_le_bytes());
}
fn put_u32(b: &mut Vec<u8>, v: u32) {
    b.extend(v.to_le_bytes());
}
fn put_opt_u64(b: &mut Vec<u8>, v: Option<u64>) {
    match v {
        Some(n) => {
            b.push(1);
            put_u64(b, n);
        }
        None => b.push(0),
    }
}

impl Trial {
    /// 将试炼状态编码为带版本号的二进制存档字节流。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        for c in self.anchor {
            b.extend(c.to_le_bytes());
        }
        put_u64(&mut b, self.run_counter);
        put_u64(&mut b, self.next_entity_id);
        put_u32(&mut b, self.participants);
        put_opt_u64(&mut b, self.absent_since_ms);
        match &self.phase {
            TrialPhase::Idle => b.push(0),
            TrialPhase::Prep { run_id, next_at_ms } => {
                b.push(1);
                put_u64(&mut b, *run_id);
                put_u64(&mut b, *next_at_ms);
            }
            TrialPhase::Wave {
                run_id,
                index,
                total,
                next_at_ms,
            } => {
                b.push(2);
                put_u64(&mut b, *run_id);
                put_u32(&mut b, *index);
                put_u32(&mut b, *total);
                put_u64(&mut b, *next_at_ms);
            }
            TrialPhase::Boss {
                run_id,
                boss_id,
                phase,
                affixes,
                enrage_at_ms,
            } => {
                b.push(3);
                put_u64(&mut b, *run_id);
                put_u64(&mut b, *boss_id);
                b.push(*phase);
                b.push(affixes.len() as u8);
                for a in affixes {
                    b.push(AFFIXES.iter().position(|x| x == a).unwrap() as u8);
                }
                put_u64(&mut b, *enrage_at_ms);
            }
            TrialPhase::Victory {
                run_id,
                at_ms,
                first_clear,
            } => {
                b.push(4);
                put_u64(&mut b, *run_id);
                put_u64(&mut b, *at_ms);
                b.push(u8::from(*first_clear));
            }
            TrialPhase::Failed {
                run_id,
                at_ms,
                reason,
            } => {
                b.push(5);
                put_u64(&mut b, *run_id);
                put_u64(&mut b, *at_ms);
                b.push(match reason {
                    FailReason::Defeated => 0,
                    FailReason::Retreated => 1,
                    FailReason::TimedOut => 2,
                });
            }
        }
        put_u32(&mut b, self.entities.len() as u32);
        for &id in &self.entities {
            put_u64(&mut b, id);
        }
        b.push(u8::from(self.first_clear_done));
        put_opt_u64(&mut b, self.first_clear_run_id);
        put_u32(&mut b, self.rewards.len() as u32);
        for reward in self.rewards.values() {
            put_u64(&mut b, reward.run_id);
            b.push(u8::from(reward.first_clear));
            b.push(u8::from(reward.claimed));
            put_u32(&mut b, reward.items.len() as u32);
            for (item, qty) in &reward.items {
                put_u32(&mut b, item.len() as u32);
                b.extend(item.as_bytes());
                put_u32(&mut b, *qty);
            }
        }
        b
    }

    /// 从二进制字节流解码并严格校验试炼状态与奖励账本。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes)?;
        let anchor = r.coords()?;
        let run_counter = r.u64()?;
        let next_entity_id = r.u64()?;
        if next_entity_id < TRIAL_ENTITY_BASE_ID {
            return Err("invalid trial entity base".into());
        }
        let participants = r.u32()?;
        let absent_since_ms = if r.flag()? { Some(r.u64()?) } else { None };
        let phase = decode_phase(&mut r)?;
        let mut entities = BTreeSet::new();
        for _ in 0..r.u32()? {
            if !entities.insert(r.u64()?) {
                return Err("duplicate trial entity".into());
            }
        }
        if let TrialPhase::Boss { boss_id, .. } = phase {
            if !entities.contains(&boss_id) {
                return Err("missing active trial boss".into());
            }
        }
        let first_clear_done = r.flag()?;
        let first_clear_run_id = if r.flag()? { Some(r.u64()?) } else { None };
        if first_clear_done != first_clear_run_id.is_some() {
            return Err("invalid first clear flag".into());
        }
        let mut rewards = BTreeMap::new();
        for _ in 0..r.u32()? {
            let run_id = r.u64()?;
            let first_clear = r.flag()?;
            let claimed = r.flag()?;
            let n = r.u32()?;
            let mut items = Vec::with_capacity((n as usize).min(32));
            for _ in 0..n {
                items.push((r.str()?, r.u32()?));
            }
            if rewards
                .insert(
                    run_id,
                    TrialReward {
                        run_id,
                        first_clear,
                        items,
                        claimed,
                    },
                )
                .is_some()
            {
                return Err("duplicate trial reward".into());
            }
        }
        r.end(Self {
            phase,
            anchor,
            run_counter,
            next_entity_id,
            participants,
            absent_since_ms,
            entities,
            first_clear_done,
            first_clear_run_id,
            rewards,
        })
    }
}

fn decode_phase(r: &mut Reader<'_>) -> Result<TrialPhase, String> {
    Ok(match r.byte()? {
        0 => TrialPhase::Idle,
        1 => TrialPhase::Prep {
            run_id: r.u64()?,
            next_at_ms: r.u64()?,
        },
        2 => {
            let (run_id, index, total, next_at_ms) = (r.u64()?, r.u32()?, r.u32()?, r.u64()?);
            if total == 0 || index == 0 || index > total || total != DEFAULT_WAVES.len() as u32 {
                return Err("invalid trial wave".into());
            }
            TrialPhase::Wave {
                run_id,
                index,
                total,
                next_at_ms,
            }
        }
        3 => {
            let (run_id, boss_id, phase, n) = (r.u64()?, r.u64()?, r.byte()?, r.byte()?);
            if !(1..=3).contains(&phase) || !(1..=2).contains(&n) {
                return Err("invalid trial boss".into());
            }
            let mut affixes = Vec::new();
            for _ in 0..n {
                let a = *AFFIXES.get(r.byte()? as usize).ok_or("invalid affix")?;
                if affixes.contains(&a) {
                    return Err("duplicate boss affix".into());
                }
                affixes.push(a);
            }
            TrialPhase::Boss {
                run_id,
                boss_id,
                phase,
                affixes,
                enrage_at_ms: r.u64()?,
            }
        }
        4 => TrialPhase::Victory {
            run_id: r.u64()?,
            at_ms: r.u64()?,
            first_clear: r.flag()?,
        },
        5 => TrialPhase::Failed {
            run_id: r.u64()?,
            at_ms: r.u64()?,
            reason: match r.byte()? {
                0 => FailReason::Defeated,
                1 => FailReason::Retreated,
                2 => FailReason::TimedOut,
                _ => return Err("invalid trial fail reason".into()),
            },
        },
        _ => return Err("invalid trial phase".into()),
    })
}
