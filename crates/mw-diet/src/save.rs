//! 饮食与厨房状态的二进制存档编解码实现。

use crate::{
    codec::*, Cabinet, DietRules, Hunger, Intensity, Kitchen, Nutrients, Pos, Variety,
    EXHAUSTION_STEP, MAX_FOOD, MILLI,
};
use std::collections::BTreeSet;

impl Hunger {
    /// 将双层饱食状态编码为第 2 版字节记录。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![2, self.bar];
        put(&mut b, self.saturation);
        put(&mut b, self.exhaustion);
        b
    }
    /// 解码饱食状态，兼容第 1 版迁移与第 2 版双层格式。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let (ver, mut d) = Reader::versioned(b)?;
        match ver {
            1 => {
                let bar = d.byte()?;
                let acc_ms = d.num()?;
                if bar > MAX_FOOD || acc_ms >= 240_000 {
                    return Err("invalid hunger".into());
                }
                d.finish(Self::with_bar(bar))
            }
            2 => {
                let bar = d.byte()?;
                let saturation = d.num()?;
                let exhaustion = d.num()?;
                if bar > MAX_FOOD
                    || saturation > u32::from(bar) * MILLI
                    || exhaustion >= EXHAUSTION_STEP
                {
                    return Err("invalid hunger".into());
                }
                d.finish(Self {
                    bar,
                    saturation,
                    exhaustion,
                })
            }
            _ => Err("unknown diet version".into()),
        }
    }
}
impl Nutrients {
    /// 将营养均衡状态编码为第 1 版字节记录。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(self.vals);
        put(&mut b, self.acc_ms);
        b
    }
    /// 从第 1 版字节记录解码并校验营养值范围与衰减余量。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let mut vals = [0; 4];
        vals.copy_from_slice(d.take(4)?);
        let acc_ms = d.num()?;
        if vals.iter().any(|&v| v > 100) || acc_ms >= 120000 {
            return Err("invalid nutrition".into());
        }
        d.finish(Self { vals, acc_ms })
    }
}
impl Variety {
    /// 将饮食多样性记录编码为第 1 版字节记录。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.0.len() as u8];
        for key in &self.0 {
            text(&mut b, key);
        }
        b
    }
    /// 从第 1 版字节记录解码饮食多样性记录（至多 12 条）。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let n = d.byte()?;
        if n > 12 {
            return Err("too many meals".into());
        }
        let mut v = Self::default();
        for _ in 0..n {
            v.0.push_back(d.text()?);
        }
        d.finish(v)
    }
}
impl Intensity {
    /// 将历史饮食强度枚举编码为第 1 版字节记录。
    pub fn encode(&self) -> Vec<u8> {
        vec![
            1,
            match self {
                Self::Relaxed => 0,
                Self::Standard => 1,
                Self::Strict => 2,
            },
        ]
    }
    /// 从第 1 版字节记录解码历史饮食强度枚举。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let v = match d.byte()? {
            0 => Self::Relaxed,
            1 => Self::Standard,
            2 => Self::Strict,
            _ => return Err("invalid intensity".into()),
        };
        d.finish(v)
    }
}
impl DietRules {
    /// 将饮食子规则开关编码为第 1 版字节记录。
    pub fn encode(&self) -> Vec<u8> {
        vec![1, u8::from(self.nutrients), u8::from(self.variety)]
    }
    /// 从第 1 版字节记录解码饮食子规则开关。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let v = Self {
            nutrients: d.flag()?,
            variety: d.flag()?,
        };
        d.finish(v)
    }
}
impl Kitchen {
    /// 将厨房水量、工序集合与橱柜列表编码为第 1 版字节记录。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        put(&mut b, self.water_micro);
        put(&mut b, self.processes.len() as u32);
        for id in &self.processes {
            text(&mut b, id);
        }
        put(&mut b, self.cabinets.len() as u32);
        for c in &self.cabinets {
            mw_coord::put_fixed(&mut b, [c.pos.x, c.pos.y, c.pos.z]);
            put(&mut b, c.dist);
            b.push(u8::from(c.reserved));
            put(&mut b, c.slots.len() as u32);
            for slot in &c.slots {
                b.push(u8::from(slot.is_some()));
                if let Some((id, n)) = slot {
                    text(&mut b, id);
                    put(&mut b, *n);
                }
            }
        }
        b
    }
    /// 从第 1 版字节记录解码并校验厨房状态（至多 32 个不重复橱柜，每柜至多 18 格）。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Reader::new(b)?;
        let mut k = Self {
            water_micro: d.num()?,
            ..Self::default()
        };
        for _ in 0..d.num()? {
            if !k.processes.insert(d.text()?) {
                return Err("duplicate process".into());
            }
        }
        let count = d.num()?;
        if count > 32 {
            return Err("too many cabinets".into());
        }
        let mut seen = BTreeSet::new();
        for _ in 0..count {
            let [x, y, z] = d.place()?;
            let pos = Pos { x, y, z };
            if !seen.insert(pos) {
                return Err("duplicate cabinet".into());
            }
            let dist = d.num()?;
            let reserved = d.flag()?;
            let n = d.num()?;
            if n > 18 {
                return Err("too many cabinet slots".into());
            }
            let mut slots = Vec::new();
            for _ in 0..n {
                slots.push(if d.flag()? {
                    Some((d.text()?, d.num()?))
                } else {
                    None
                });
            }
            k.cabinets.push(Cabinet {
                pos,
                dist,
                reserved,
                slots,
            });
        }
        d.finish(k)
    }
}
