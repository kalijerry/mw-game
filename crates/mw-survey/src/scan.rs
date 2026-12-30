//! 探测器与分级视图。视图只展示玩家已取得的读数，不把当前真值替换进去。
use crate::{Entry, Layer, Reading, SiteKey, SiteKind};

/// 1 至 3 级探测器的水平扫描半径（方块）。
pub const DETECTOR_RANGE: [i64; 3] = [48, 96, 160];

/// 世界中单个矿床的真值快照，仅供扫描与视图生成使用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepositInfo {
    /// 矿床场地键。
    pub key: SiteKey,
    /// 主矿种名称或标识。
    pub main: String,
    /// 伴生组分列表（名称与数值）。
    pub comps: Vec<(String, u32)>,
    /// 矿床带编号。
    pub band: u8,
    /// 当前实际剩余块数。
    pub remaining: u32,
    /// 矿床主矿根世界坐标。
    pub root: [i64; 3],
}

/// 世界中单个流体田的真值快照，仅供扫描与视图生成使用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldInfo {
    /// 流体田场地键。
    pub key: SiteKey,
    /// 流体名称或标识。
    pub fluid: String,
    /// 当前实际剩余储量千分比（`0..=1000`）。
    pub reserve_permille: u32,
}

/// 供探测器查询矿床与流体田范围快照的世界只读适配器。
pub trait SurveyWorld {
    /// 以方块为单位的水平闭区间。
    fn deposits_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<DepositInfo>;
    /// 查询以方块为单位的水平闭区间内的流体田快照。
    fn fields_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<FieldInfo>;
    /// 使用田格编号作键时，适配器在这里提供田的方块坐标，保持存档键不变。
    fn field_position(&self, field: &FieldInfo) -> [i64; 3] {
        field.key.pos
    }
}

fn inside(at: [i64; 3], pos: [i64; 3], range: i64) -> bool {
    let (dx, dz) = (at[0].abs_diff(pos[0]), at[2].abs_diff(pos[2]));
    let r = range as u64;
    dx <= r && dz <= r && dx * dx + dz * dz <= r * r
}

/// 使用指定档位（`1..=3`）探测器扫描水平圆形范围内的矿床与流体田；非法档位返回空列表。
pub fn scan(w: &dyn SurveyWorld, tier: u8, at: [i64; 3], now_ms: u64) -> Vec<(SiteKey, Entry)> {
    if !(1..=3).contains(&tier) {
        return vec![];
    }
    let radius = DETECTOR_RANGE[usize::from(tier - 1)];
    let [x, _, z] = at;
    let (x0, z0) = (x.saturating_sub(radius), z.saturating_sub(radius));
    let (x1, z1) = (x.saturating_add(radius), z.saturating_add(radius));
    let mut hits = Layer::default();
    let reading = |remaining| Entry {
        level: tier,
        reading: (tier == 3).then_some(Reading {
            remaining,
            at_ms: now_ms,
        }),
        vein_meta: None,
    };
    for d in w.deposits_in(x0, z0, x1, z1) {
        if d.key.kind == SiteKind::Deposit && inside(at, d.key.pos, radius) {
            hits.record(d.key, reading(d.remaining));
        }
    }
    for f in w.fields_in(x0, z0, x1, z1) {
        if f.key.kind == SiteKind::FluidField && inside(at, w.field_position(&f), radius) {
            hits.record(f.key, reading(f.reserve_permille));
        }
    }
    hits.entries.into_iter().collect()
}

impl Layer {
    /// 执行一次 [`scan`] 并将全部命中条目合并写入当前图层，返回命中数量。
    pub fn scan_into(&mut self, w: &dyn SurveyWorld, tier: u8, at: [i64; 3], now_ms: u64) -> usize {
        let hits = scan(w, tier, at, now_ms);
        let n = hits.len();
        for (k, e) in hits {
            self.record(k, e);
        }
        n
    }
}

/// 按玩家知识等级裁剪后的矿床只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DepositView {
    /// 主矿种（等级 >= 1 可见）。
    pub main: Option<String>,
    /// 伴生组分列表（等级 >= 2 可见）。
    pub comps: Option<Vec<(String, u32)>>,
    /// 矿床带编号（等级 >= 2 可见）。
    pub band: Option<u8>,
    /// 实测剩余块数读数（等级 == 3 可见）。
    pub remaining: Option<Reading>,
    /// 矿根世界坐标（等级 == 3 可见）。
    pub root: Option<[i64; 3]>,
}

/// 根据矿床真值与玩家勘测条目生成分级视图；等级不在 `1..=3` 时返回 `None`。
pub fn deposit_view(info: &DepositInfo, e: &Entry) -> Option<DepositView> {
    if !(1..=3).contains(&e.level) {
        return None;
    }
    Some(DepositView {
        main: Some(info.main.clone()),
        comps: (e.level >= 2).then(|| info.comps.clone()),
        band: (e.level >= 2).then_some(info.band),
        remaining: if e.level == 3 { e.reading } else { None },
        root: (e.level == 3).then_some(info.root),
    })
}

/// 按玩家知识等级裁剪后的流体田只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldView {
    /// 流体名称或标识。
    pub fluid: String,
    /// 实测储量千分比读数（等级 == 3 可见）。
    pub reserve_permille: Option<Reading>,
}

/// 根据流体田真值与玩家勘测条目生成分级视图；等级不在 `1..=3` 时返回 `None`。
pub fn field_view(info: &FieldInfo, e: &Entry) -> Option<FieldView> {
    (1..=3).contains(&e.level).then(|| FieldView {
        fluid: info.fluid.clone(),
        reserve_permille: if e.level == 3 { e.reading } else { None },
    })
}
