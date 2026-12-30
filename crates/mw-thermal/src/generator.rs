//! 液体与气体燃烧发电机的规格预设、燃料缓冲推进与二进制编解码。

use crate::codec::{Dec, DecodeError, Enc};
use crate::{bounded, heat_of, milli_heat, Burn, Fuel, InsertError, Mu, Units};

/// 燃烧发电机规格参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenSpec {
    /// 额定最大输出，单位/秒。
    pub max_out: Units,
    /// 燃料热转电效率，单位百分比。
    pub efficiency_pct: u64,
    /// 允许投入的燃料燃烧类别。
    pub accepts: &'static [Burn],
}

/// 一级液体燃料发电机预设（30 单位/秒，效率 60%）。
pub const FUEL_GEN_T1: GenSpec = GenSpec {
    max_out: 30,
    efficiency_pct: 60,
    accepts: &[Burn::Liquid],
};
/// 一级燃气发电机预设（30 单位/秒，效率 60%）。
pub const GAS_GEN_T1: GenSpec = GenSpec {
    accepts: &[Burn::Gas],
    ..FUEL_GEN_T1
};
/// 二级液体燃料发电机预设（90 单位/秒，效率 60%）。
pub const FUEL_GEN_T2: GenSpec = GenSpec {
    max_out: 90,
    ..FUEL_GEN_T1
};
/// 大型燃烧室单发电口预设（270 单位/秒，效率 80%，接受液体与气体燃料）。
pub const LARGE_COMBUSTOR_PORT: GenSpec = GenSpec {
    max_out: 270,
    efficiency_pct: 80,
    accepts: &[Burn::Liquid, Burn::Gas],
};
const SPECS: [GenSpec; 4] = [FUEL_GEN_T1, GAS_GEN_T1, FUEL_GEN_T2, LARGE_COMBUSTOR_PORT];

/// 可变状态的燃烧发电机实例。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generator {
    spec: GenSpec,
    heat: u64,
    buffer_x100: u64,
}

impl Generator {
    /// 按预设规格新建空载发电机；未知规格会触发 panic。
    pub fn new(spec: GenSpec) -> Self {
        assert!(SPECS.contains(&spec), "unknown generator preset");
        Self {
            spec,
            heat: 0,
            buffer_x100: 0,
        }
    }
    /// 投入 `n` 份数量燃料（固体为件，流体为毫升），校验是否在表中及类别是否匹配。
    pub fn insert(&mut self, fuel: &Fuel, n: u64) -> Result<(), InsertError> {
        if heat_of(fuel.id) != Some(fuel) {
            return Err(InsertError::NotFuel);
        }
        if !self.spec.accepts.contains(&fuel.burn) {
            return Err(InsertError::WrongClass);
        }
        self.heat = self.heat.saturating_add(milli_heat(fuel, n));
        Ok(())
    }
    /// 当前待烧燃料存量，单位毫热。
    pub fn heat_milli(&self) -> u64 {
        self.heat
    }
    /// 内部已转换输出缓冲，向下取整为毫单位。
    pub fn buffer_mu(&self) -> Mu {
        self.buffer_x100 / 100
    }
    /// 内部已转换输出缓冲，单位百分之一毫单位。
    pub fn buffer_x100(&self) -> u64 {
        self.buffer_x100
    }
    /// Explicitly stage up to one second of output for a pending switch.
    /// Normal idle ticks never refill the buffer or burn fuel.
    pub fn prime_buffer(&mut self) -> u64 {
        let capacity = self.spec.max_out * 100_000;
        let used = self
            .heat
            .min((capacity - self.buffer_x100) / self.spec.efficiency_pct);
        self.heat -= used;
        self.buffer_x100 += used * self.spec.efficiency_pct;
        used
    }
    /// 推进 `dt_ms` 毫秒，负载按 `max_out` 封顶；返回 `(输出毫单位, 消耗毫热)`。
    pub fn advance(&mut self, dt_ms: u64, load_units_s: u64) -> (Mu, u64) {
        let eff = u128::from(self.spec.efficiency_pct);
        let want = u128::from(load_units_s.min(self.spec.max_out)) * u128::from(dt_ms);
        let buffer = u128::from(self.buffer_x100);
        let available = u128::from(self.heat) * eff + buffer;
        let out = bounded(want.min(available / 100));
        let cost = u128::from(out) * 100;
        let burnt = cost.saturating_sub(buffer).div_ceil(eff);
        self.buffer_x100 = (buffer + burnt * eff - cost) as u64;
        self.heat -= burnt as u64;
        (out, burnt as u64)
    }
    /// 将发电机状态编码为带版本与类型标签的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(1);
        e.byte(SPECS.iter().position(|s| s == &self.spec).unwrap() as u8);
        e.word(self.heat);
        e.word(self.buffer_x100);
        e.finish()
    }
    /// 从字节序列解码并校验发电机状态。
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 1)?;
        let spec = *SPECS.get(d.byte()? as usize).ok_or(DecodeError::Invalid)?;
        let heat = d.word()?;
        let buffer_x100 = d.word()?;
        if buffer_x100 > spec.max_out * 100_000 {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self {
            spec,
            heat,
            buffer_x100,
        })
    }
}
