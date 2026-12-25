//! 作物表按存档顺序核对。规则库的 v1 生长记录未暴露温室截止时间，
//! 在版本检查后读取相应字段，避免按外层步长轮询成熟状态。
use crate::{coords, field::Bed, FarmSystem, Pos};
use mw_crops::{GhStock, Greenhouse, Plot, RegenSpot, Soil, Traits};
use mw_genome::{Climate, Dec, Enc};
use std::collections::BTreeMap;
mod decode;

fn growth(d: &mut Dec<'_>, farm: &FarmSystem) -> Result<(u16, Traits, Option<u64>), String> {
    let c = d.u16()?;
    let def = farm.crops.defs.get(c as usize).ok_or("未知农作物编号")?;
    let t = Traits {
        growth: d.u8()?,
        fruit: d.u8()?,
        resist: d.u8()?,
    };
    let stage = d.u8()?;
    if stage == 0 || stage > def.stages {
        return Err("作物阶段非法".into());
    }
    let at = d.u64()?;
    let phase = d.u8()?;
    d.u32()?;
    Ok((c, t, (phase == 1).then_some(at)))
}

fn put(e: &mut Enc, pos: Pos) {
    for v in [pos.x, pos.y, pos.z] {
        coords::put(e, v);
    }
}
/// v1 的格是槽号，v2 的格是三个有符号坐标。
fn take(d: &mut Dec<'_>, version: u32) -> Result<Pos, String> {
    if version == 1 {
        return Ok(Pos::slot(d.u8()?));
    }
    Ok(Pos::new(
        coords::take(d)?,
        coords::take(d)?,
        coords::take(d)?,
    ))
}

type Slots = BTreeMap<usize, (u16, Option<u64>)>;
impl FarmSystem {
    pub(super) fn inspect(&self) -> Result<Slots, String> {
        let mut e = Enc::new();
        self.house.encode(&mut e);
        let bytes = e.finish();
        let mut d = Dec::new(&bytes);
        let version = d.u8()?;
        let slot_count = match (version, d.u8()?) {
            (1, 3) => 8,
            (1, 4) => 32,
            _ => return Err("温室版本或等级非法".into()),
        };
        d.u8()?;
        d.u8()?;
        d.u32()?;
        let mut slots = Slots::new();
        for i in 0..slot_count {
            if d.u8()? == 0 {
                continue;
            }
            let (id, _, deadline) = growth(&mut d, self)?;
            if d.u8()? == 1 {
                d.str()?;
            }
            match d.u8()? {
                0 => (),
                1 => {
                    d.str()?;
                }
                2 => {
                    for _ in 0..d.u8()? {
                        d.u16()?;
                    }
                }
                3 => {
                    d.u32()?;
                }
                4 => {
                    d.u64()?;
                }
                5 => {
                    for _ in 0..d.u32()? {
                        d.str()?;
                        d.u32()?;
                    }
                }
                _ => return Err("未知温室状态".into()),
            }
            slots.insert(i, (id, deadline));
        }
        d.finish()?;
        Ok(slots)
    }
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u64(self.now)
            .u64(self.seed)
            .u16(self.crops.defs.len() as u16);
        for c in &self.crops.defs {
            e.str(&c.id);
        }
        e.u8(self.climate.temp)
            .u8(self.climate.humid)
            .u8(self.watered.into());
        e.u32(self.plots.len() as u32);
        for (&pos, p) in &self.plots {
            let mut inner = Enc::new();
            p.plot.encode(&mut inner);
            put(&mut e, pos);
            e.str(p.below.as_deref().unwrap_or(""))
                .bytes(&inner.finish());
            p.soil.encode(&mut e);
        }
        e.u32(self.sticks.len() as u32);
        for (&pos, &t) in &self.sticks {
            put(&mut e, pos);
            e.u64(t);
        }
        e.u32(self.tilled.len() as u32);
        for (&pos, soil) in &self.tilled {
            put(&mut e, pos);
            soil.encode(&mut e);
        }
        self.house.encode(&mut e);
        self.stock.encode(&mut e);
        for s in self.spots {
            s.encode(&mut e);
        }
        e.u32(self.outputs.len() as u32);
        for (id, n) in &self.outputs {
            e.str(id).u64(*n);
        }
        e.u32(self.seeds.len() as u32);
        for (&(c, g, f, r), &n) in &self.seeds {
            e.u16(c).u8(g).u8(f).u8(r).u64(n);
        }
        e.u8(self.gh_modules.growth)
            .u8(self.gh_modules.harvest.into())
            .u32(self.stock.warm_ml)
            .bytes(&self.victory.encode());
        e.finish()
    }
}
