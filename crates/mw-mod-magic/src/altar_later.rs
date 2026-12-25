//! 生质祭坛后续批宿主封装，接入 `mw-rites::magic_life_essence_altar_later`。
//!
//! 覆盖保鲜箱、便携祭坛、陶罐、区域装置（催长/放置/整地）与宝珠符文容量加成。
//! 五种刻印生质扣费见 `sigils` 模块。

use crate::tuning::{
    AREA_DEVICE_SIDE, GROWER_COST_ML, GROWER_PERIOD_MS, JAR_CAP_ML, ORB_RUNE_BONUS_PCT,
    ORB_RUNE_MAX_COUNT, PORTABLE_ALTAR_CAP_ML, PORTABLE_ALTAR_SPEED_PER_S, STASIS_BOX_SLOTS,
};
use mw_rites::magic_life_essence_altar_later::{
    in_area, level_column, level_fill, orb_rune_cap, place_missing, portable_run_ms,
    reactor_may_take, spoil_advance, AreaRun, Grower, Jar, Liquid,
};
use mw_rites::RiteError;
use std::collections::BTreeMap;

/// 存档还原催长装置时允许重放的步数硬上限，避免异常存档阻塞。
const MAX_GROWER_REPLAY_TICKS: u64 = 10_000;

/// 保鲜箱容量格数（待平衡）。
pub fn stasis_slots() -> u32 {
    STASIS_BOX_SLOTS
}

/// 保鲜箱内腐烂计时推进量：箱内返回 0，箱外照常返回 `dt_ms`。
pub fn stasis_spoil_ms(dt_ms: u64, in_stasis: bool) -> u64 {
    spoil_advance(dt_ms, in_stasis)
}

/// 反应釜能否自动取用该物品：保鲜箱内食物不可自动取用。
pub fn reactor_can_withdraw(in_stasis: bool) -> bool {
    reactor_may_take(in_stasis)
}

/// 便携祭坛储量上限（毫升）。
pub fn portable_cap_ml() -> u32 {
    PORTABLE_ALTAR_CAP_ML
}

/// 便携祭坛灌注速度（毫升每秒）。
pub fn portable_speed_per_s() -> u32 {
    PORTABLE_ALTAR_SPEED_PER_S
}

/// 计算便携祭坛完成灌注所需游戏毫秒数。
pub fn estimate_portable_ms(cost_ml: u32, stored_ml: u32, inflow_per_s: u32) -> u64 {
    portable_run_ms(cost_ml, stored_ml, inflow_per_s)
}

/// 宝珠符文加成后的生质账户上限（毫升）。
pub fn orb_account_cap(base_cap_ml: u32, runes: u32) -> u32 {
    debug_assert_eq!(ORB_RUNE_MAX_COUNT, 4);
    debug_assert_eq!(ORB_RUNE_BONUS_PCT, 10);
    orb_rune_cap(base_cap_ml, runes)
}

/// 陶罐宿主包装，仅允许同时存放一种液体并支持版本化存读档。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EssenceJar {
    inner: Jar,
}

impl EssenceJar {
    /// 装入液体，返回实际装入毫升数。
    pub fn fill(&mut self, liquid: Liquid, ml: u32) -> Result<u32, RiteError> {
        self.inner.fill(liquid, ml)
    }

    /// 倒出最多 `ml` 毫升，返回实际倒出量。
    pub fn pour(&mut self, ml: u32) -> u32 {
        self.inner.pour(ml)
    }

    /// 查看当前液体类型与毫升数。
    pub fn contents(&self) -> Option<(Liquid, u32)> {
        self.inner.contents()
    }

    /// 编码为定长二进制字节。
    pub fn encode(&self) -> Vec<u8> {
        match self.inner.contents() {
            None => vec![1, 0],
            Some((liq, ml)) => {
                let tag = match liq {
                    Liquid::Water => 1,
                    Liquid::Biomass => 2,
                };
                let mut out = Vec::with_capacity(6);
                out.extend([1, tag]);
                out.extend(ml.to_le_bytes());
                out
            }
        }
    }

    /// 解码并校验液体枚举、容量上限与尾字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "陶罐存档无效";
        match bytes {
            [1, 0] => Ok(Self::default()),
            [1, tag @ (1 | 2), rest @ ..] if rest.len() == 4 => {
                let ml = u32::from_le_bytes(rest.try_into().unwrap());
                if ml == 0 || ml > JAR_CAP_ML {
                    return Err(BAD.into());
                }
                let liquid = if *tag == 1 {
                    Liquid::Water
                } else {
                    Liquid::Biomass
                };
                let mut jar = Self::default();
                jar.fill(liquid, ml).map_err(|_| BAD)?;
                Ok(jar)
            }
            _ => Err(BAD.into()),
        }
    }
}

/// 区域催长装置宿主包装，按种子确定性挑选作物并支持存读档。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaGrower {
    seed: u64,
    timer_ms: u64,
    ticks: u64,
    inner: Grower,
}

impl AreaGrower {
    /// 以随机种子构建区域催长装置。
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            timer_ms: 0,
            ticks: 0,
            inner: Grower::new(seed),
        }
    }

    /// 推进 `dt_ms` 毫秒并返回本次被催长的作物下标列表。
    pub fn step(&mut self, dt_ms: u64, balance_ml: &mut u32, crops: usize) -> Vec<usize> {
        let out = self.inner.step(dt_ms, balance_ml, crops);
        self.ticks = self.ticks.saturating_add(out.len() as u64);
        let total = self.timer_ms.saturating_add(dt_ms);
        let used = (out.len() as u64).saturating_mul(GROWER_PERIOD_MS);
        self.timer_ms = total.saturating_sub(used).min(GROWER_PERIOD_MS);
        out
    }

    /// 已累计的催长触发次数。
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// 编码为定长二进制字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(25);
        out.push(1);
        out.extend(self.seed.to_le_bytes());
        out.extend(self.timer_ms.to_le_bytes());
        out.extend(self.ticks.to_le_bytes());
        out
    }

    /// 解码并校验周期边界、重放上限与尾字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "区域催长装置存档无效";
        let [1, rest @ ..] = bytes else {
            return Err(BAD.into());
        };
        let (seed_b, rest) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let (timer_b, rest) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        let (ticks_b, tail) = rest.split_first_chunk::<8>().ok_or(BAD)?;
        if !tail.is_empty() {
            return Err(BAD.into());
        }
        let seed = u64::from_le_bytes(*seed_b);
        let timer_ms = u64::from_le_bytes(*timer_b);
        let ticks = u64::from_le_bytes(*ticks_b);
        if timer_ms > GROWER_PERIOD_MS || ticks > MAX_GROWER_REPLAY_TICKS {
            return Err(BAD.into());
        }
        let mut inner = Grower::new(seed);
        for _ in 0..ticks {
            let mut bal = GROWER_COST_ML;
            inner.step(GROWER_PERIOD_MS, &mut bal, 1);
        }
        let mut zero = 0;
        inner.step(timer_ms, &mut zero, 0);
        Ok(Self {
            seed,
            timer_ms,
            ticks,
            inner,
        })
    }
}

/// 判断相对偏移是否落在区域装置范围（以装置为中心 9×9×9）。
pub fn area_in_bounds(dx: i64, dy: i64, dz: i64) -> bool {
    let half = AREA_DEVICE_SIDE / 2;
    let range = -half..=half;
    if !range.contains(&dx) || !range.contains(&dy) || !range.contains(&dz) {
        return false;
    }
    in_area(dx as i32, dy as i32, dz as i32)
}

/// 运行一次区域放置补缺计算。
pub fn run_area_place(
    need: &BTreeMap<String, u32>,
    container: &mut BTreeMap<String, u32>,
) -> AreaRun {
    place_missing(need, container)
}

/// 计算单列整地需挖除与需补填的方块数；越出规则范围时返回错误。
pub fn calc_level_column(current: i64, target: i64) -> Result<(u32, u32), String> {
    let cur = i32::try_from(current).map_err(|_| "高度超出整地规则范围")?;
    let tgt = i32::try_from(target).map_err(|_| "高度超出整地规则范围")?;
    Ok(level_column(cur, tgt))
}

/// 从容器扣除整地所需方块并返回实际放置与缺口。
pub fn run_area_level_fill(
    block: &str,
    fill: u32,
    container: &mut BTreeMap<String, u32>,
) -> AreaRun {
    level_fill(block, fill, container)
}
