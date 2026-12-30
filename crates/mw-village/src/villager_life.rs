//! 村民昼夜作息、工位认领转职、每日两次补货配额、自主繁殖与傀儡召唤判定。
//! 全部规则只依赖游戏时间与 64 位 [`Coord`]，不含墙钟、线程或随机源。

use crate::pricing::{day_window, RESTOCKS_PER_DAY};
use crate::resident::Profession;
use crate::village_styles::WorkstationKind;
use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 繁殖时每位成年村民需要消耗的食物点数。
pub const BREED_FOOD_THRESHOLD: u32 = 12;
/// 惊吓触发铁傀儡自然生成的最少村民数。
pub const IRON_GOLEM_PANIC_MIN_VILLAGERS: u32 = 3;
/// 聚会触发铁傀儡自然生成的最少村民数。
pub const IRON_GOLEM_GOSSIP_MIN_VILLAGERS: u32 = 5;
/// 同村铁傀儡自然生成冷却时间（游戏毫秒）。
pub const IRON_GOLEM_COOLDOWN_MS: u64 = 30_000;
/// 铁傀儡与雪傀儡手动召唤使用的雕瓜方块键。
pub const CARVED_GOURD_BLOCK: &str = "carved_gourd";
/// 铁傀儡手动召唤使用的铁块键。
pub const IRON_BLOCK_ID: &str = "iron_block";
/// 雪傀儡手动召唤使用的雪块键。
pub const SNOW_BLOCK_ID: &str = "snow_block";
/// 雪傀儡移动时铺雪且投掷雪球。
pub const SNOW_GOLEM_LEAVES_SNOW_TRAIL: bool = true;
/// 雪傀儡投掷物键名。
pub const SNOW_GOLEM_PROJECTILE: &str = "snowball";

/// 昼夜作息时段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayPhase {
    /// 清晨醒来走出屋舍。
    Wake,
    /// 白天在工位工作并可补货。
    Work,
    /// 午后在中心铜钟广场聚会社交。
    Gather,
    /// 傍晚自由闲逛。
    Idle,
    /// 夜间回床入睡。
    Sleep,
}

/// 村民当前应执行的行为状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VillagerActivity {
    /// 回床入睡。
    Sleep,
    /// 前往或停留工位。
    Work,
    /// 前往中心铜钟广场社交。
    Gather,
    /// 村内漫游。
    Roam,
    /// 遇敌怪逃避。
    Flee,
}

/// 按游戏时刻换算昼夜作息时段（把一天均分为 24 小时）。
pub const fn day_phase(sim_ms: u64, day_ms: u64) -> DayPhase {
    let safe_day = if day_ms < 24 { 24 } else { day_ms };
    let hour = (((sim_ms % safe_day) as u128) * 24 / (safe_day as u128)) as u8;
    match hour {
        6 => DayPhase::Wake,
        7..=11 | 14..=17 => DayPhase::Work,
        12..=13 => DayPhase::Gather,
        18..=19 => DayPhase::Idle,
        _ => DayPhase::Sleep,
    }
}

/// 结合时段与敌怪威胁决定村民当前活动。
pub const fn choose_activity(phase: DayPhase, threat_nearby: bool) -> VillagerActivity {
    if threat_nearby {
        return VillagerActivity::Flee;
    }
    match phase {
        DayPhase::Sleep => VillagerActivity::Sleep,
        DayPhase::Work => VillagerActivity::Work,
        DayPhase::Gather => VillagerActivity::Gather,
        DayPhase::Wake | DayPhase::Idle => VillagerActivity::Roam,
    }
}

/// 每日两次补货配额跟踪器。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestockTracker {
    /// 最近一次补货所在的游戏日。
    pub day: u64,
    /// 当日已使用的补货次数（`0..=`[`RESTOCKS_PER_DAY`]）。
    pub used_today: u8,
    /// 当日最近一次补货的槽位（`0` 上午，`1` 下午）。
    pub last_slot: Option<u8>,
}

impl RestockTracker {
    /// 尝试补货；仅在 [`DayPhase::Work`] 且位于工位时允许，每日最多两次且每槽位一次。
    pub fn try_restock(
        &mut self,
        sim_ms: u64,
        day_ms: u64,
        at_work: bool,
        phase: DayPhase,
    ) -> bool {
        if !at_work || phase != DayPhase::Work {
            return false;
        }
        let (day, slot) = day_window(sim_ms, day_ms);
        if day != self.day {
            self.day = day;
            self.used_today = 0;
            self.last_slot = None;
        }
        if self.used_today >= RESTOCKS_PER_DAY || self.last_slot == Some(slot) {
            return false;
        }
        self.used_today += 1;
        self.last_slot = Some(slot);
        true
    }
}

/// 一位村民的作息、床铺、工位与繁殖状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LifeRecord {
    /// 世界内唯一编号。
    pub id: u64,
    /// 是否为幼年村民。
    pub is_child: bool,
    /// 当前职业；未认领工位时为空。
    pub profession: Option<Profession>,
    /// 累计交易经验（`> 0` 后锁定职业不可转职）。
    pub xp: u32,
    /// 已认领床铺的世界格坐标。
    pub bed: Option<[Coord; 3]>,
    /// 已认领工位的世界格坐标与类型。
    pub workstation: Option<([Coord; 3], WorkstationKind)>,
    /// 背包内可用于繁殖分享的食物点数。
    pub food_points: u32,
    /// 每日补货配额记录。
    pub restock: RestockTracker,
}

impl LifeRecord {
    /// 创建一位未认领床铺与工位的新成年村民。
    pub fn new_adult(id: u64) -> Self {
        let restock = RestockTracker::default();
        Self {
            id,
            is_child: false,
            profession: None,
            xp: 0,
            bed: None,
            workstation: None,
            food_points: 0,
            restock,
        }
    }
    /// 认领床铺坐标。
    pub fn claim_bed(&mut self, pos: [Coord; 3]) {
        self.bed = Some(pos);
    }
    /// 释放床铺认领。
    pub fn release_bed(&mut self) {
        self.bed = None;
    }
    /// 认领工位并按规则转职：幼年不能认领；已有交易经验时仅允许认领本职业工位。
    pub fn claim_workstation(&mut self, pos: [Coord; 3], kind: WorkstationKind) -> bool {
        if self.is_child {
            return false;
        }
        let target = kind.profession();
        if self.xp > 0 && self.profession.is_some() && self.profession != Some(target) {
            return false;
        }
        self.workstation = Some((pos, kind));
        self.profession = Some(target);
        true
    }
    /// 释放工位；若尚未交易（`xp == 0`），同步回到无职业状态。
    pub fn release_workstation(&mut self) {
        self.workstation = None;
        if self.xp == 0 {
            self.profession = None;
        }
    }
}

/// 判断两位村民在当前空床数量下是否满足自主繁殖条件。
pub const fn can_breed(a: &LifeRecord, b: &LifeRecord, spare_beds: u32) -> bool {
    !a.is_child
        && !b.is_child
        && a.id != b.id
        && spare_beds > 0
        && a.food_points >= BREED_FOOD_THRESHOLD
        && b.food_points >= BREED_FOOD_THRESHOLD
}

/// 满足繁殖条件时消耗双亲食物点数并产出一名幼年村民。
pub fn try_breed(
    a: &mut LifeRecord,
    b: &mut LifeRecord,
    spare_beds: u32,
    child_id: u64,
) -> Option<LifeRecord> {
    if !can_breed(a, b, spare_beds) {
        return None;
    }
    a.food_points -= BREED_FOOD_THRESHOLD;
    b.food_points -= BREED_FOOD_THRESHOLD;
    let mut child = LifeRecord::new_adult(child_id);
    child.is_child = true;
    Some(child)
}

/// 铁傀儡自然生成判定输入。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GolemSpawnCtx {
    /// 附近有效村民数量。
    pub villager_count: u32,
    /// 是否存在已认领的床铺。
    pub has_claimed_beds: bool,
    /// 村民是否处于受惊吓状态。
    pub panicked: bool,
    /// 村民是否正在午后聚会。
    pub gathering: bool,
    /// 附近是否已存在铁傀儡。
    pub golem_nearby: bool,
    /// 当前游戏时刻（毫秒）。
    pub now_ms: u64,
    /// 上次自然生成铁傀儡的游戏时刻（毫秒）。
    pub last_spawn_ms: Option<u64>,
}

/// 按惊吓或聚会条件确定性判断是否应自然生成巡护铁傀儡。
pub const fn should_spawn_iron_golem(ctx: &GolemSpawnCtx) -> bool {
    if !ctx.has_claimed_beds || ctx.golem_nearby {
        return false;
    }
    if let Some(last) = ctx.last_spawn_ms {
        if ctx.now_ms < last.saturating_add(IRON_GOLEM_COOLDOWN_MS) {
            return false;
        }
    }
    (ctx.panicked && ctx.villager_count >= IRON_GOLEM_PANIC_MIN_VILLAGERS)
        || (ctx.gathering && ctx.villager_count >= IRON_GOLEM_GOSSIP_MIN_VILLAGERS)
}

/// 检查以 `head` 为雕瓜顶部的铁傀儡 T 字铁块结构（支持 X 或 Z 轴双臂）。
pub fn match_iron_golem_pattern(
    head: [Coord; 3],
    get_block: impl Fn([Coord; 3]) -> Option<&'static str>,
) -> Option<[[Coord; 3]; 5]> {
    let [head, upper, lower] = match_pillar(head, IRON_BLOCK_ID, &get_block)?;
    let (x, y, z) = (head[0], upper[1], head[2]);
    let x_arms = x.checked_sub(1).zip(x.checked_add(1));
    let z_arms = z.checked_sub(1).zip(z.checked_add(1));
    for (pair, is_x) in [(x_arms, true), (z_arms, false)] {
        if let Some((a, b)) = pair {
            let (l, r) = if is_x {
                ([a, y, z], [b, y, z])
            } else {
                ([x, y, a], [x, y, b])
            };
            if get_block(l) == Some(IRON_BLOCK_ID) && get_block(r) == Some(IRON_BLOCK_ID) {
                return Some([head, upper, lower, l, r]);
            }
        }
    }
    None
}

/// 检查以 `head` 为雕瓜顶部的雪傀儡双雪块结构。
pub fn match_snow_golem_pattern(
    head: [Coord; 3],
    get_block: impl Fn([Coord; 3]) -> Option<&'static str>,
) -> Option<[[Coord; 3]; 3]> {
    match_pillar(head, SNOW_BLOCK_ID, &get_block)
}

fn match_pillar(
    head: [Coord; 3],
    body_block: &'static str,
    get_block: impl Fn([Coord; 3]) -> Option<&'static str>,
) -> Option<[[Coord; 3]; 3]> {
    if get_block(head) != Some(CARVED_GOURD_BLOCK) {
        return None;
    }
    let upper = [head[0], head[1].checked_sub(1)?, head[2]];
    let lower = [head[0], head[1].checked_sub(2)?, head[2]];
    (get_block(upper) == Some(body_block) && get_block(lower) == Some(body_block))
        .then_some([head, upper, lower])
}
