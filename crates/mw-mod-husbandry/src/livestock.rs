//! 个体畜牧状态：挤奶与剪毛冷却、手喂繁殖、幼体成长及散养家禽定时产蛋。
//! 所有时间均为整数毫秒，不读取系统时钟、不使用线程或浮点。

use crate::host::*;
use crate::pasture::species_index;
use mw_runtime::Coord;
use std::collections::{BTreeMap, BTreeSet};
mod interact;

/// 挤奶冷却时长，毫秒。
pub const MILK_COOLDOWN_MS: u64 = 60_000;
/// 剪毛冷却时长，毫秒。
pub const SHEAR_COOLDOWN_MS: u64 = 60_000;
/// 单次剪毛掉落绒毛数量。
pub const SHEAR_YIELD: u32 = 2;
/// 手喂进入繁殖意愿的持续时长，毫秒。
pub const LOVE_DURATION_MS: u64 = 30_000;
/// 配对繁殖后的冷却时长，毫秒。
pub const BREED_COOLDOWN_MS: u64 = 60_000;
/// 手喂繁殖配对的最大距离，毫米。
pub const BREED_RADIUS_MM: i64 = 8_000;
/// 散养成年家禽产蛋间隔，毫秒。
pub const EGG_LAY_INTERVAL_MS: u64 = 120_000;
/// 直接手喂繁殖出生幼体的默认成长期，毫秒。
pub const DIRECT_JUVENILE_MS: u64 = 30_000;

/// 单只牲畜的个体状态记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnimalRecord {
    /// 幼体成年时刻（毫秒），不大于当前时刻表示成年。
    pub juvenile_until_ms: Option<u64>,
    /// 繁殖意愿过期时刻（毫秒）。
    pub love_until_ms: Option<u64>,
    /// 繁殖冷却结束时刻（毫秒）。
    pub breed_cooldown_ms: u64,
    /// 挤奶冷却结束时刻（毫秒）。
    pub milk_cooldown_ms: u64,
    /// 剪毛冷却结束时刻（毫秒）。
    pub shear_cooldown_ms: u64,
    /// 散养家禽下一次产蛋时刻（毫秒）。
    pub next_egg_ms: Option<u64>,
}

/// 对牲畜使用手持物品的交互结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum AnimalUse {
    /// 成功挤奶。
    Milked { item: &'static str, count: u32 },
    /// 成功剪毛。
    Sheared { item: &'static str, count: u32 },
    /// 喂食成功，进入繁殖意愿。
    FedLove,
    /// 与附近配偶配对并产下幼体。
    Bred { baby_id: u64 },
    /// 喂食幼体，剩余成长期缩短 25%。
    FedJuvenile { remaining_ms: u64, matured: bool },
    /// 幼体尚不能挤奶或剪毛。
    Juvenile { remaining_ms: u64 },
    /// 挤奶、剪毛或繁殖仍在冷却中。
    Cooldown { remaining_ms: u64 },
    /// 已处于繁殖意愿中。
    AlreadyInLove,
    /// 未触发任何畜牧交互。
    Ignored,
}

/// 牲畜当前只读状态摘要。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnimalStatus {
    /// 幼体剩余成长期（毫秒），成年为 `None`。
    pub juvenile_remaining_ms: Option<u64>,
    /// 是否处于繁殖意愿中。
    pub in_love: bool,
    /// 剩余挤奶冷却（毫秒）。
    pub milk_cooldown_ms: u64,
    /// 剩余剪毛冷却（毫秒）。
    pub wool_cooldown_ms: u64,
}

/// 全部受追踪牲畜的个体状态表，按生物编号有序存档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Livestock {
    pub(crate) records: BTreeMap<u64, AnimalRecord>,
}

fn dist_sq(a: [Coord; 3], b: [Coord; 3]) -> i128 {
    (0..3)
        .map(|i| (i128::from(a[i]) - i128::from(b[i])).pow(2))
        .sum()
}
fn mid_mm(a: [Coord; 3], b: [Coord; 3]) -> [Coord; 3] {
    [0, 1, 2].map(|i| (a[i] + b[i]).div_euclid(2) as Coord)
}
fn harvest(slot: &mut u64, step: u64, now: u64, ok: AnimalUse) -> AnimalUse {
    if *slot > now {
        return AnimalUse::Cooldown {
            remaining_ms: *slot - now,
        };
    }
    *slot = now.saturating_add(step);
    ok
}

impl Livestock {
    /// 登记一只新生幼体。
    pub fn register_juvenile(&mut self, id: u64, now: u64, duration_ms: u64) {
        if duration_ms > 0 {
            self.records.entry(id).or_default().juvenile_until_ms =
                Some(now.saturating_add(duration_ms));
        }
    }
    /// 记录一对成年牲畜已完成配对繁殖并登记幼体。
    pub fn mark_bred_pair(&mut self, a: u64, b: u64, baby_id: u64, now: u64) {
        let cd = now.saturating_add(BREED_COOLDOWN_MS);
        for id in [a, b] {
            let r = self.records.entry(id).or_default();
            (r.love_until_ms, r.breed_cooldown_ms) = (None, cd);
        }
        self.register_juvenile(baby_id, now, DIRECT_JUVENILE_MS);
    }
    /// 移除指定生物的个体状态。
    pub fn remove(&mut self, actor_id: u64) {
        self.records.remove(&actor_id);
    }
    /// 查询指定生物在 `now` 的状态摘要。
    pub fn status(&self, id: u64, now: u64) -> AnimalStatus {
        let Some(r) = self.records.get(&id) else {
            return AnimalStatus::default();
        };
        AnimalStatus {
            juvenile_remaining_ms: r.juvenile_until_ms.filter(|&t| t > now).map(|t| t - now),
            in_love: r.love_until_ms.is_some_and(|t| t > now),
            milk_cooldown_ms: r.milk_cooldown_ms.saturating_sub(now),
            wool_cooldown_ms: r.shear_cooldown_ms.saturating_sub(now),
        }
    }
    fn is_juvenile(&self, id: u64, now: u64) -> bool {
        self.records
            .get(&id)
            .is_some_and(|r| r.juvenile_until_ms.is_some_and(|t| t > now))
    }
    fn can_pair(&self, s: &Stray, species: &str, now: u64) -> bool {
        s.species == species
            && self.records.get(&s.id).is_some_and(|r| {
                r.juvenile_until_ms.is_none_or(|t| t <= now)
                    && r.breed_cooldown_ms <= now
                    && r.love_until_ms.is_some_and(|t| t > now)
            })
    }
    fn mate_for(
        &self,
        me: &Stray,
        pool: &[Stray],
        skip: &BTreeSet<u64>,
        now: u64,
    ) -> Option<(u64, [Coord; 3])> {
        let max_sq = i128::from(BREED_RADIUS_MM).pow(2);
        pool.iter()
            .filter(|s| {
                s.id != me.id && !skip.contains(&s.id) && self.can_pair(s, &me.species, now)
            })
            .filter_map(|s| {
                let d = dist_sq(me.pos_mm, s.pos_mm);
                (d <= max_sq).then_some((d, s.id, s.pos_mm))
            })
            .min_by_key(|&(d, id, _)| (d, id))
            .map(|(_, id, pos)| (id, mid_mm(me.pos_mm, pos)))
    }
}
