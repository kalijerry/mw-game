//! 作物三项数值性状（长势、结实、抗性）的缩放公式与遗传漂移规则。

use mw_genome::{purpose, Roller};

/// 单项数值性状的最大值（15）。
pub const TRAIT_MAX: u8 = 15;
/// 作物或种子携带的三项数值性状（每项 0–15）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Traits {
    /// 长势：缩短阶段时长，并每 5 级增加 1 点每阶段养分需求。
    pub growth: u8,
    /// 结实：每级提升 8% 产量倍率。
    pub fruit: u8,
    /// 抗性：每 5 级拓宽 1 档温湿度耐受窗口（至多 3 档）。
    pub resist: u8,
}
/// 野生品系的默认性状（2、2、2）。
pub const WILD_TRAITS: Traits = Traits {
    growth: 2,
    fruit: 2,
    resist: 2,
};

impl Traits {
    pub(crate) fn valid(self) -> bool {
        self.growth.max(self.fruit).max(self.resist) <= TRAIT_MAX
    }
}

/// 计算单阶段耗时（毫秒）：按长势与节奏百分数两步向上取整，上限为 `u32::MAX`。
pub fn stage_ms(base_ms: u32, growth: u8, pacing_percent: u32) -> u32 {
    let base = (u64::from(base_ms) * 100).div_ceil(100 + 5 * u64::from(growth));
    let paced = (base * u64::from(pacing_percent)).div_ceil(100);
    paced.min(u64::from(u32::MAX)) as u32
}
/// 按结实性状返回产量倍率百分数（`100 + 8 * fruit`）。
pub fn yield_percent(fruit: u8) -> u32 {
    100 + 8 * u32::from(fruit)
}
/// 按抗性性状返回温湿度窗口额外拓宽档数（`resist / 5`，上限 3）。
pub fn tol_bonus(resist: u8) -> u8 {
    (resist / 5).min(3)
}
/// 按长势性状返回每阶段所需养分（`1 + growth / 5`）。
pub fn nutrient_per_stage(growth: u8) -> u32 {
    1 + u32::from(growth) / 5
}
/// 将万分比掷骰（0–9999）映射为性状遗传漂移量（−1、0、+1 或 +2）。
pub fn drift(roll: u16) -> i8 {
    match roll {
        0..=1499 => -1,
        1500..=6999 => 0,
        7000..=8999 => 1,
        _ => 2,
    }
}

/// 结合双亲性状均值与确定性随机漂移生成子代性状；双亲同值且不低于 8 时锁定该性状但仍消耗一次取样。
pub fn inherit_traits(a: Traits, b: Traits, r: &mut dyn Roller) -> Traits {
    let mut pick = |x: u8, y: u8, code: u32| {
        let avg = ((u64::from(x) + u64::from(y)) / 2) as u8;
        // 双亲同为高值时锁定该性状。仍消耗本次取样，后续性状的序列不变。
        let delta = drift(r.next(purpose::CROPS | code));
        if x == y && x >= 8 {
            return x;
        }
        avg.saturating_add_signed(delta).min(TRAIT_MAX)
    };
    Traits {
        growth: pick(a.growth, b.growth, 5),
        fruit: pick(a.fruit, b.fruit, 6),
        resist: pick(a.resist, b.resist, 7),
    }
}
