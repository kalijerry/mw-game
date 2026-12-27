//! 存档：版本、时间片，然后每件一行。

use crate::{ColdKind, ColdReading, ColdSite, CATALOG};
use mw_cold::Grade;
use mw_machine::Factory;
use mw_world::{put_pos, take_pos};

const VERSION: u8 = 1;

impl ColdSite {
    /// 存档字节。每件记坐标、名字和上次分到的千分比（管子和冷源记 `u16::MAX`）。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend(self.slice.to_le_bytes());
        for (&pos, &part) in &self.pieces {
            put_pos(&mut out, pos);
            let name = CATALOG[part].0;
            out.push(name.len() as u8);
            out.extend(name.as_bytes());
            let share = self.readings.get(&pos).map_or(u16::MAX, |r| r.permille);
            out.extend(share.to_le_bytes());
        }
        out
    }

    /// 读回存档；清单里已经没有的件跳过。不足原因到下一个整刻重算时补上。
    pub fn load(&mut self, factory: &mut Factory, bytes: &[u8]) -> Result<(), String> {
        const SHORT: &str = "冷量状态长度不对";
        let (&version, rest) = bytes.split_first().ok_or("冷量状态为空")?;
        if version != VERSION {
            return Err("冷量状态版本不对".into());
        }
        let (slice, mut rest) = rest.split_first_chunk().ok_or(SHORT)?;
        let (mut pieces, mut readings) = (Vec::new(), Vec::new());
        while !rest.is_empty() {
            let pos = take_pos(&mut rest)?;
            let (&len, tail) = rest.split_first().ok_or(SHORT)?;
            let (name, tail) = tail.split_at_checked(len.into()).ok_or(SHORT)?;
            let (share, tail) = tail.split_first_chunk().ok_or(SHORT)?;
            rest = tail;
            let Some(part) = CATALOG.iter().position(|(n, _)| n.as_bytes() == name) else {
                continue;
            };
            pieces.push((pos, part));
            let permille = u16::from_le_bytes(*share);
            let kind = CATALOG[part].1;
            let wanted = match kind {
                ColdKind::Chiller { water, .. } => Some((Grade::CoolingWater, water)),
                _ => crate::solve::wanted(kind).map(|(grade, demand, _)| (grade, demand)),
            };
            if let Some((grade, demand)) = wanted.filter(|_| permille <= 1000) {
                let short = None;
                readings.push((
                    pos,
                    ColdReading {
                        grade,
                        demand,
                        permille,
                        short,
                    },
                ));
            }
        }
        self.slice = u64::from_le_bytes(*slice);
        self.pieces = pieces.into_iter().collect();
        self.readings = readings.into_iter().collect();
        self.dirty = false;
        self.relink(factory);
        Ok(())
    }
}
