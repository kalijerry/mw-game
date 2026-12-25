//! 五种生质刻印扣费与速采持续开关封装，接入 `mw-rites::magic_life_essence_altar_later`。

use crate::tuning::HASTE_SIGIL_ML_PER_S;
use mw_rites::magic_life_essence_altar_later::{
    click_cost_ml, compress, spend, water_click, Haste,
};
use mw_rites::RiteError;

/// 五种生质刻印类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigilKind {
    /// 压缩刻印（单次 1 毫升，需 ≥9 个同种物品）。
    Compress,
    /// 照明刻印（单次 1 毫升）。
    Light,
    /// 催长刻印（单次 5 毫升）。
    Grow,
    /// 注水刻印（单次 2 毫升，高温区禁用）。
    Water,
    /// 速采刻印（持续开启每秒 2 毫升，+20% 采掘速度）。
    Haste,
}

impl SigilKind {
    /// 对应的物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Compress => "base:sigil_compress",
            Self::Light => "base:sigil_light",
            Self::Grow => "base:sigil_grow",
            Self::Water => "base:sigil_water",
            Self::Haste => "base:sigil_haste",
        }
    }
}

/// 查询刻印的单次点击生质费用（毫升）；速采按秒扣费返回 `None`。
pub fn sigil_click_cost(id: &str) -> Option<u32> {
    click_cost_ml(id)
}

/// 从生质账户扣费，不足时不扣并返回缺口。
pub fn charge_account(balance_ml: &mut u32, cost: u32) -> Result<(), RiteError> {
    spend(balance_ml, cost)
}

/// 触发一次普通点击刻印（照明或催长），按规则扣费。
pub fn apply_sigil_click(kind: SigilKind, balance_ml: &mut u32) -> Result<u32, RiteError> {
    if !matches!(kind, SigilKind::Light | SigilKind::Grow) {
        return Err(RiteError::Refused("请使用对应刻印专用接口".into()));
    }
    let cost = click_cost_ml(kind.id())
        .ok_or_else(|| RiteError::Refused("该刻印不支持单次点击".into()))?;
    spend(balance_ml, cost)?;
    Ok(cost)
}

/// 触发一次压缩刻印。
pub fn apply_compress_sigil(items: u32, balance_ml: &mut u32) -> Result<(u32, u32), RiteError> {
    compress(items, balance_ml)
}

/// 触发一次注水刻印。
pub fn apply_water_sigil(balance_ml: &mut u32, in_hot_zone: bool) -> Result<(), RiteError> {
    water_click(balance_ml, in_hot_zone)
}

/// 速采刻印持续开关状态，支持无损存读档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SigilHaste {
    on: bool,
    carry_milli: u32,
    inner: Haste,
}

impl SigilHaste {
    /// 启用速采刻印；账户不足 1 秒用量时拒绝。
    pub fn enable(&mut self, balance_ml: u32) -> Result<(), RiteError> {
        self.inner.enable(balance_ml)?;
        self.on = true;
        Ok(())
    }

    /// 推进 `dt_ms` 毫秒按秒扣费，扣不起时自动关闭；返回是否仍开启。
    pub fn step(&mut self, dt_ms: u64, balance_ml: &mut u32) -> bool {
        let before_on = self.on;
        let still = self.inner.step(dt_ms, balance_ml);
        if before_on && still {
            let milli = u64::from(self.carry_milli)
                .saturating_add(dt_ms.saturating_mul(u64::from(HASTE_SIGIL_ML_PER_S)));
            self.carry_milli = (milli % 1_000) as u32;
        } else {
            self.carry_milli = 0;
        }
        self.on = still;
        still
    }

    /// 当前是否开启。
    pub fn is_active(&self) -> bool {
        self.on
    }

    /// 当前采掘速度（千分比）：开启 1200，关闭 1000。
    pub fn speed_permille(&self) -> u32 {
        self.inner.speed_permille()
    }

    /// 编码为定长版本化字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(6);
        out.extend([1, u8::from(self.on)]);
        out.extend(self.carry_milli.to_le_bytes());
        out
    }

    /// 解码并校验开关状态、余量奇偶边界与尾字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "速采刻印存档无效";
        let [1, on_b @ (0 | 1), rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let Ok(raw) = <[u8; 4]>::try_from(rest) else {
            return Err(BAD.into());
        };
        let carry_milli = u32::from_le_bytes(raw);
        let on = *on_b == 1;
        if carry_milli >= 1_000 || (!on && carry_milli != 0) {
            return Err(BAD.into());
        }
        let mut inner = Haste::default();
        if on {
            if HASTE_SIGIL_ML_PER_S == 0 || carry_milli % HASTE_SIGIL_ML_PER_S != 0 {
                return Err(BAD.into());
            }
            let mut dummy = HASTE_SIGIL_ML_PER_S;
            inner.enable(dummy).map_err(|_| BAD)?;
            let dt = u64::from(carry_milli / HASTE_SIGIL_ML_PER_S);
            if dt > 0 {
                inner.step(dt, &mut dummy);
            }
        }
        Ok(Self {
            on,
            carry_milli,
            inner,
        })
    }
}
