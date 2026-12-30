//! [`Boiler`] 与 [`SteamEngine`] 的紧凑二进制编解码实现。

use super::*;
use crate::codec::{Dec, DecodeError, Enc};
impl Boiler {
    /// 将锅炉状态编码为带版本与类型标签的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(2);
        e.byte(self.spec.boxes as u8);
        for v in [
            u64::from(self.heat_ppm),
            self.steam,
            self.credit,
            self.saved,
            self.warm_loss as u64,
            (self.warm_loss >> 64) as u64,
        ] {
            e.word(v)
        }
        e.finish()
    }
    /// 从字节序列解码并校验锅炉状态。
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 2)?;
        let spec = match d.byte()? {
            1 => SMALL_BOILER,
            n @ 2..=9 => brick_boiler(n.into()),
            _ => return Err(DecodeError::Invalid),
        };
        let heat = d.word()?;
        let steam = d.word()?;
        let credit = d.word()?;
        let saved = d.word()?;
        let warm_loss = u128::from(d.word()?) | (u128::from(d.word()?) << 64);
        d.finish()?;
        if heat > HOT.into()
            || heat % 5 != 0
            || steam >= ML as u64
            || credit >= spec.efficiency_pct * 40_000
        {
            return Err(DecodeError::Invalid);
        }
        Ok(Self {
            spec,
            heat_ppm: heat as u32,
            steam,
            credit,
            saved,
            warm_loss,
        })
    }
}

impl SteamEngine {
    /// 将基础蒸汽机状态编码为带版本与类型标签的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(3);
        e.word(self.credit_mu);
        e.finish()
    }
    /// 从字节序列解码并校验基础蒸汽机状态。
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 3)?;
        let credit_mu = d.word()?;
        if credit_mu >= 250 {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self { credit_mu })
    }
}
