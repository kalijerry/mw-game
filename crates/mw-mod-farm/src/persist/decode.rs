//! 从 `persist` 拆出：`decode`。

use super::*;

impl FarmSystem {
    pub(in super::super) fn decode(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(bytes);
        let mut s = self.clone();
        s.now = d.u64()?;
        if d.u64()? != s.seed || usize::from(d.u16()?) != s.crops.defs.len() {
            return Err("农田种子或作物表不符".into());
        }
        for c in &s.crops.defs {
            if c.id != d.str()? {
                return Err("作物名称表已改变".into());
            }
        }
        s.climate = Climate {
            temp: d.u8()?,
            humid: d.u8()?,
        };
        if s.climate.temp > 4 || s.climate.humid > 2 {
            return Err("气候越界".into());
        }
        s.watered = match d.u8()? {
            0 => false,
            1 => true,
            _ => return Err("供水状态错误".into()),
        };
        s.plots.clear();
        s.tilled.clear();
        let count = if version == 1 {
            d.u16()?.into()
        } else {
            d.u32()?
        };
        for _ in 0..count {
            let i = take(&mut d, version)?;
            let block = d.str()?;
            let below = (!block.is_empty()).then(|| block.to_owned());
            let payload = d.bytes()?;
            let mut r = Dec::new(payload);
            let plot = Plot::decode(&mut r)?;
            r.finish()?;
            let mut r = Dec::new(payload);
            if r.u8()? != 1 {
                return Err("未知田地版本".into());
            }
            let (crop, traits, _) = growth(&mut r, &s)?;
            let soil = Soil::decode(&mut d)?;
            if s.plots
                .insert(
                    i,
                    Bed {
                        crop,
                        traits,
                        plot,
                        soil,
                        below,
                    },
                )
                .is_some()
            {
                return Err("重复种植格".into());
            }
        }
        s.sticks.clear();
        let count = if version == 1 {
            d.u16()?.into()
        } else {
            d.u32()?
        };
        for _ in 0..count {
            let i = take(&mut d, version)?;
            s.empty(i)?;
            let t = d.u64()?;
            if t <= s.now {
                return Err("杂交时刻已过".into());
            }
            s.sticks.insert(i, t);
        }
        if version >= 2 {
            for _ in 0..d.u32()? {
                let pos = take(&mut d, version)?;
                let soil = Soil::decode(&mut d)?;
                if s.empty(pos).is_err() || s.tilled.insert(pos, soil).is_some() {
                    return Err("重复耕地".into());
                }
            }
        }
        s.house = Greenhouse::decode(&mut d)?;
        s.slots = s.inspect()?;
        s.stock = GhStock::decode(&mut d)?;
        for spot in &mut s.spots {
            *spot = RegenSpot::decode(&mut d)?;
        }
        s.outputs.clear();
        for _ in 0..d.u32()? {
            let id = d.str()?;
            let n = d.u64()?;
            if n == 0
                || n > u64::MAX / 2
                || !(id == "base:fiber" || s.crops.defs.iter().any(|c| c.produce == id))
                || s.outputs.insert(id.into(), n).is_some()
            {
                return Err("收获仓存档非法".into());
            }
        }
        s.seeds.clear();
        if version >= 3 {
            for _ in 0..d.u32()? {
                let k = (d.u16()?, d.u8()?, d.u8()?, d.u8()?);
                let n = d.u64()?;
                let max = mw_crops::TRAIT_MAX;
                if n == 0
                    || n > u64::MAX / 2
                    || usize::from(k.0) >= s.crops.defs.len()
                    || k.1.max(k.2).max(k.3) > max
                    || s.seeds.insert(k, n).is_some()
                {
                    return Err("种子库存档非法".into());
                }
            }
        }
        s.gh_modules = Default::default();
        if version >= 4 {
            s.gh_modules.growth = d.u8()?;
            s.gh_modules.harvest = match d.u8()? {
                0 => false,
                1 => true,
                _ => return Err("温室模块存档非法".into()),
            };
            if !s.gh_modules.fits(s.house.tier()) {
                return Err("温室模块存档非法".into());
            }
        }
        if version >= 5 {
            s.stock.warm_ml = d.u32()?;
        }
        s.victory = if version >= 6 {
            crate::AgriVictoryState::decode(d.bytes()?)?
        } else {
            crate::AgriVictoryState::default()
        };
        d.finish()?;
        Ok(s)
    }
}
