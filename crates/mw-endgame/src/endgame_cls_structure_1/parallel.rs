//! 从 `endgame_cls_structure_1` 拆出：`parallel`、`ring_count`、`fit_modules` 等。

use super::*;

/// 由环块的编号（1 到 3）得环数：必须从 1 起连续。
pub fn ring_count(placed: &[u8]) -> Result<u8, SlotError> {
    let n = placed.iter().copied().max().unwrap_or(0);
    let ok = n <= MAX_RINGS && (1..=n).all(|r| placed.contains(&r));
    if ok {
        Ok(n)
    } else {
        Err(SlotError::BadRings)
    }
}

/// 检查摆放：底座数不超过 `2 × 环数`，舱数不超过底座数（一个底座装一个舱）。
pub fn fit_modules(rings: u8, sockets: u32, bays: u32) -> Result<(), SlotError> {
    let slots = SLOTS_PER_RING * rings as u32;
    if sockets > slots {
        return Err(SlotError::TooManySockets { slots });
    }
    if bays > sockets {
        return Err(SlotError::TooManyBays { sockets });
    }
    Ok(())
}

/// 高温锭只能送入冷却位，送去别处被拒绝。
pub fn route_hot_ingot(dest: Dest) -> bool {
    dest == Dest::CoolingSlot
}

/// 抓取存档。
pub fn save_core(core: &Core, tree: &Tree) -> CoreSave {
    CoreSave {
        core: core.save(),
        nodes: tree.owned().to_vec(),
        plasma_built: tree.plasma_built,
    }
}

/// 读档：按购买顺序重放节点（前置自然满足），点数视为足够。
pub fn load_core(s: &CoreSave) -> (Core, Tree) {
    let mut core = Core::new();
    core.load(s.core);
    let mut tree = Tree::default();
    tree.plasma_built = s.plasma_built;
    for &n in &s.nodes {
        let _ = tree.buy(n, u64::MAX);
    }
    (core, tree)
}

/// 核心还能烧多少毫秒（含最后不足一份的余量），熄火为 `None`；与 [`Core::burn`] 的熄火时刻一致。
pub fn fuel_left_ms(core: &Core, perks: &Perks) -> Option<u64> {
    let k = core.level() as u64;
    let rate = 10 * k * k * (100 - perks.fuel_saving_pct.min(100) as u64);
    if !core.lit() || rate == 0 {
        return None;
    }
    Some(((core.stock() + 1) * DIVISOR - core.acc()).div_ceil(rate) - 1)
}

/// 汇总五类结构的读数；`input`、`demand` 为储能塔当前每秒输入与被要求的输出。
pub fn overview(
    (core, perks): (&Core, &Perks),
    cat: &CatalystForge,
    (tower, input, demand): (&Tower, u64, u64),
    collector: &Collector,
    resolver: &Resolver,
) -> Overview {
    Overview {
        fuel_left_ms: fuel_left_ms(core, perks),
        catalyst_ml: cat.catalyst_ml,
        residue_ml: cat.residue_ml,
        tower_units: tower.stored_units(),
        tower_eta: tower.eta(input, demand),
        particle_ms: collector.progress_ms(),
        resolver_permille: resolver
            .active()
            .map(|a| (a.progress_ms as u64 * 1000 / a.rings.batch_ms() as u64) as u32),
    }
}

impl BayKind {
    /// 当前燃烧档 `k` 下的并行数；等离子舱要 k ≥ 3，终局合成舱要 k = 5 且已开放许可。
    pub fn parallel(self, k: u8, perks: &Perks, license: bool) -> Result<u32, BayBlocked> {
        match self {
            BayKind::Smelt => Ok(Bay::Smelt.parallel(k, perks)),
            BayKind::Molten => Ok(Bay::Melt.parallel(k, perks)),
            BayKind::Plasma if k < 3 => Err(BayBlocked::NeedLevel(3)),
            BayKind::Plasma => Ok(Bay::Plasma.parallel(k, perks)),
            BayKind::Final if k != 5 => Err(BayBlocked::NeedLevel(5)),
            BayKind::Final if !license => Err(BayBlocked::NeedLicense),
            BayKind::Final => Ok(1),
        }
    }
}
