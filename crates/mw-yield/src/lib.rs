//! 精密产品的良率：一批里出多少合格品，只由开工时的加工条件决定，不掷随机数。
//!
//! 用法：每项条件（洁净度、设备精度、套刻）配一张分档表 [`Scale`]，开工时读一次数，
//! 交给 [`grade`] 得到合格数和废品数，这批锁定不再变。几项条件取最差的一项，
//! 各项都到最高档就是满产；有一项低于最低档，或者算下来一件合格品都没有，就不开工。
//! 废品数等于标称数减合格数，调用方把它换成可回收的废料。
//! 下单算批数用 [`batches_for`]，按实际合格数算，不按标称数。
//!
//! 本包不依赖世界、物品和机器，谁要分级都直接用这一套。

/// 决定良率的加工条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factor {
    /// 厂房洁净度，读数是百分数。
    Cleanliness,
    /// 设备精度。
    Precision,
    /// 多层图形的套刻。
    Overlay,
}

/// 一项条件的分档表。
#[derive(Debug, PartialEq, Eq)]
pub struct Scale {
    pub factor: Factor,
    /// （读数下限，合格千分比），按下限从高到低排。
    pub steps: &'static [(u32, u32)],
}

/// 洁净车间的洁净度分档：99 起满产，95 起八分之七，90 起四分之三，再低不开工。
pub const CLEANLINESS: Scale = Scale {
    factor: Factor::Cleanliness,
    steps: &[(99, 1000), (95, 875), (90, 750)],
};

/// 单台机器的设备精度分档，读数是机器比“满产档”低几档换算出的余量：2 满产，1 八分之七，0 四分之三。
pub const PRECISION: Scale = Scale {
    factor: Factor::Precision,
    steps: &[(2, 1000), (1, 875), (0, 750)],
};

impl Scale {
    /// 这个读数落在哪一档的合格千分比；低于最低档为 `None`。
    pub fn permille(&self, value: u32) -> Option<u32> {
        let step = self.steps.iter().find(|&&(min, _)| value >= min);
        step.map(|&(_, share)| share.min(1000))
    }
}

/// 激光工位的光路精度分档，读数见 `mw_optics`：90 起满产，70 起八分之七，55 起四分之三。
pub const ALIGNMENT: Scale = Scale {
    factor: Factor::Precision,
    steps: &[(90, 1000), (70, 875), (55, 750)],
};

/// 开工时的一个读数。
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub scale: &'static Scale,
    pub value: u32,
}

/// 一批的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Batch {
    pub good: u32,
    pub scrap: u32,
    /// 是哪项条件压低了产量；满产为 `None`。
    pub limit: Option<Factor>,
}

/// 按各项读数给一批 `nominal` 件定级。`None` 表示不该开工。没有任何读数就是满产。
pub fn grade(nominal: u32, readings: &[Reading]) -> Option<Batch> {
    let mut share = 1000;
    let mut limit = None;
    for reading in readings {
        let own = reading.scale.permille(reading.value)?;
        if own < share {
            (share, limit) = (own, Some(reading.scale.factor));
        }
    }
    // 向下取整：不够一件的那部分算废品。
    let good = (u64::from(nominal) * u64::from(share) / 1000) as u32;
    (good > 0).then(|| Batch {
        good,
        scrap: nominal - good,
        limit: limit.filter(|_| good < nominal),
    })
}

/// 要 `want` 件合格品、每批出 `good` 件时开几批；`good` 为 0 时做不出来。
pub fn batches_for(want: u64, good: u32) -> Option<u64> {
    (good > 0).then(|| want.div_ceil(u64::from(good)))
}
