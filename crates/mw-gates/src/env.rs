//! 防护服、设备适配和密封舱。所有时间均按游戏毫秒计。
use crate::codec::Reader;

/// 环境温度等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temp {
    /// 严寒。
    Cold,
    /// 适宜。
    Mild,
    /// 酷热。
    Hot,
}
/// 环境气压等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressure {
    /// 无气压（真空）。
    None,
    /// 低气压（稀薄）。
    Thin,
    /// 常压。
    Normal,
    /// 高气压（浓密）。
    Thick,
}
/// 区域环境参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Env {
    /// 温度等级。
    pub temp: Temp,
    /// 气压等级。
    pub pressure: Pressure,
    /// 辐射等级。
    pub radiation: u8,
}
/// 防护服配置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Suit {
    /// 是否具备温控隔热能力。
    pub insulation: bool,
    /// 是否具备气密耐压能力。
    pub seal: bool,
    /// 辐射屏蔽等级。
    pub shield: u8,
}

/// 野外便携护盾的屏蔽等级上限。
pub const FIELD_SHIELD_LIMIT: u8 = 1;

/// 统计当前防护服相对环境的未防护缺口数（温控、气密各计 1，外加未屏蔽的辐射级差）。
pub fn unprotected(env: &Env, s: &Suit) -> u32 {
    u32::from(env.temp != Temp::Mild && !s.insulation)
        + u32::from(env.pressure != Pressure::Normal && !s.seal)
        + u32::from(env.radiation.saturating_sub(s.shield))
}

/// 计算野外每秒消耗的防护额度（基础 1 加未防护缺口数）。
pub fn drain_per_s(env: &Env, s: &Suit) -> u32 {
    1 + unprotected(env, s)
}

/// 所处位置类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// 野外暴露环境。
    Outdoors,
    /// 庇护处，可持续恢复额度。
    Shelter,
}
/// 推进防护额度产生的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaEvent {
    /// 未触发送回事件。
    None,
    /// 额度首次归零，触发送回。
    Recalled {
        /// 送回时刻，从首次推进起算，单位为游戏毫秒。
        at_ms: u64,
    },
}

/// 防护额度计时器（内部按毫份与累计毫秒记录）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    milli: u64,
    elapsed: u64,
}

impl Quota {
    const CAP: u64 = 600000;
    /// 创建满额（600 份）且尚未开始计时的防护额度。
    pub fn full() -> Self {
        Self {
            milli: Self::CAP,
            elapsed: 0,
        }
    }
    /// 当前剩余整份防护额度。
    pub fn units(&self) -> u64 {
        self.milli / 1000
    }
    /// 当前剩余防护额度，单位为毫份。
    pub fn milli_units(&self) -> u64 {
        self.milli
    }

    /// 送回时刻从首次推进起算。额度为零时不重复触发；切换到庇护处后开始恢复。
    pub fn step(&mut self, env: &Env, s: &Suit, place: Place, dt_ms: u64) -> QuotaEvent {
        let start = self.elapsed;
        self.elapsed = self.elapsed.saturating_add(dt_ms);
        match place {
            Place::Shelter => {
                self.milli = self
                    .milli
                    .saturating_add(dt_ms.saturating_mul(20))
                    .min(Self::CAP);
            }
            Place::Outdoors if self.milli > 0 => {
                let rate = u64::from(drain_per_s(env, s));
                let needed = self.milli.div_ceil(rate);
                if dt_ms >= needed {
                    self.milli = 0;
                    return QuotaEvent::Recalled {
                        at_ms: start.saturating_add(needed),
                    };
                }
                self.milli -= dt_ms * rate;
            }
            Place::Outdoors => {}
        }
        QuotaEvent::None
    }

    /// 将防护额度状态编码为版本 1 的小端字节串。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        b.extend(self.milli.to_le_bytes());
        b.extend(self.elapsed.to_le_bytes());
        b
    }
    /// 从版本 1 小端字节串解码防护额度并校验上限。
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let milli = r.u64()?;
        let elapsed = r.u64()?;
        r.end()?;
        if milli > Self::CAP {
            return Err("防护额度超过上限");
        }
        Ok(Self { milli, elapsed })
    }
}

/// 设备适配检查发现的缺失防护项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// 缺少温控隔热防护。
    Insulation,
    /// 缺少气密耐压防护。
    Seal,
    /// 缺少的辐射屏蔽等级差。
    Shield(u8),
}

/// 检查设备在指定环境下缺少的防护项；处于密封舱内时忽略温度与气压。
pub fn fit_check(
    env: &Env,
    fitted_insulation: bool,
    fitted_seal: bool,
    fitted_shield: u8,
    in_cabin: bool,
) -> Vec<Missing> {
    let mut missing = vec![];
    if !in_cabin {
        if env.temp != Temp::Mild && !fitted_insulation {
            missing.push(Missing::Insulation);
        }
        if env.pressure != Pressure::Normal && !fitted_seal {
            missing.push(Missing::Seal);
        }
    }
    if fitted_shield < env.radiation {
        missing.push(Missing::Shield(env.radiation - fitted_shield));
    }
    missing
}

/// 计算密封舱每分钟耗气份数（按体积每 100 格向上取整）。
pub fn gas_per_min(volume_cells: u32) -> u32 {
    volume_cells.div_ceil(100)
}

/// 密封舱耗气状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cabin {
    volume_cells: u32,
    sealed: bool,
    // 累计分子：每 60 个计数是一毫份。跨拆墙、恢复和存档保留余数。
    weighted_ms: u128,
}

impl Cabin {
    /// 创建指定格子体积的未密封舱体。
    pub fn new(volume_cells: u32) -> Self {
        Self {
            volume_cells,
            sealed: false,
            weighted_ms: 0,
        }
    }
    /// 返回上一次推进时的密封状态。
    pub fn sealed(&self) -> bool {
        self.sealed
    }
    /// 按当前是否密封推进指定游戏毫秒，密封期间累计耗气分子。
    pub fn step(&mut self, sealed: bool, dt_ms: u64) {
        self.sealed = sealed;
        if sealed {
            let cost = u128::from(gas_per_min(self.volume_cells)) * u128::from(dt_ms);
            self.weighted_ms = self.weighted_ms.saturating_add(cost);
        }
    }
    /// 已累计消耗的整份气体数量。
    pub fn consumed_units(&self) -> u64 {
        u64::try_from(self.weighted_ms / 60000).unwrap_or(u64::MAX)
    }
    /// 已累计消耗的气体数量，单位为毫份。
    pub fn consumed_milli(&self) -> u128 {
        self.weighted_ms / 60
    }

    /// 将密封舱状态编码为版本 1 的小端字节串。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.sealed as u8];
        b.extend(self.volume_cells.to_le_bytes());
        b.extend(self.weighted_ms.to_le_bytes());
        b
    }
    /// 从版本 1 小端字节串解码密封舱状态。
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        let sealed = r.flag()?;
        let volume_cells = r.u32()?;
        let weighted_ms = r.u128()?;
        r.end()?;
        Ok(Self {
            volume_cells,
            sealed,
            weighted_ms,
        })
    }
}
