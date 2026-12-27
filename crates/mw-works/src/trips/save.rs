//! 胶囊账的存档格式，日志里也整份写它。

use std::collections::BTreeMap;

use mw_save::{Reader, Writer};

use super::{Named, Stop, Trip, Trips};
use crate::capsule::CAPSULES;

const VERSION: u32 = 1;

impl Trips {
    /// 存档和日志用的整份账。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(VERSION).u32(self.trips.len() as u32);
        for t in &self.trips {
            for stop in [&t.from, &t.to] {
                w.str(&stop.dim).pos(stop.pos);
            }
            w.u8(t.channel).u8(t.size).u8(u8::from(t.back));
            w.u64(t.due_ms).u32(t.goods.len() as u32);
            for (item, n) in &t.goods {
                w.str(item).u64(*n);
            }
        }
        w.finish()
    }

    /// 读回 [`Trips::encode`] 的结果。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u32()? != VERSION {
            return Err("胶囊账的版本不认识".into());
        }
        let mut trips = Vec::new();
        for _ in 0..r.u32()? {
            let mut stop = || -> Result<Stop, String> {
                Ok(Stop {
                    dim: r.str()?.to_owned(),
                    pos: r.pos()?,
                })
            };
            let (from, to) = (stop()?, stop()?);
            let (channel, size, back) = (r.u8()?, r.u8()?, r.u8()? != 0);
            if usize::from(size) >= CAPSULES.len() {
                return Err("胶囊档位不认识".into());
            }
            let due_ms = r.u64()?;
            let mut goods = Named::new();
            for _ in 0..r.u32()? {
                goods.push((r.str()?.to_owned(), r.u64()?));
            }
            trips.push(Trip {
                from,
                to,
                channel,
                size,
                goods,
                due_ms,
                back,
            });
        }
        Ok(Self {
            trips,
            last: BTreeMap::new(),
        })
    }
}
