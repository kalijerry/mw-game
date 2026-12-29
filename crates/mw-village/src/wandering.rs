//! 流浪商人及其两只饰毯驮兽的纯规则与生命周期（无墙钟、无线程、固定 64 位坐标）。

use crate::pricing::splitmix64;
use crate::{Ledger, OfferBook};
use mw_coord::{coord, gap_sq, Coord};
use serde::{Deserialize, Serialize};

/// 流浪商人的生物种类名。
pub const WANDERING_TRADER_KIND: &str = "base:wandering_trader";
/// 饰毯驮兽的生物种类名。
pub const PACK_BEAST_KIND: &str = "base:pack_beast";

/// 流浪商人半身宽，毫米。
pub const WANDERER_HALF_WIDTH_MM: i32 = 300;
/// 流浪商人身高，毫米。
pub const WANDERER_HEIGHT_MM: i32 = 1_750;
/// 流浪商人行走速度，毫米每秒。
pub const WANDERER_SPEED_MM_S: i64 = 650;
/// 驮兽半身宽，毫米。
pub const PACK_BEAST_HALF_WIDTH_MM: i32 = 420;
/// 驮兽身高，毫米。
pub const PACK_BEAST_HEIGHT_MM: i32 = 1_600;
/// 驮兽行走速度，毫米每秒。
pub const PACK_BEAST_SPEED_MM_S: i64 = 800;

/// 每次拜访间隔（默认 3 个游戏日，以 `day_ms` 计算）。
pub const WANDERER_INTERVAL_DAYS: u64 = 3;
/// 单次停留时长（默认 2 个游戏日）。
pub const WANDERER_STAY_DAYS: u64 = 2;
/// 拴绳最大安全牵引距离，毫米。
pub const LEASH_MAX_MM: i64 = 4_000;
/// 每次拜访携带的稀有出售品条数。
pub const WANDERER_SELL_PICKS: usize = 6;
/// 每次拜访收购的基础物资条数。
pub const WANDERER_BUY_PICKS: usize = 2;
/// 饰毯颜色数量（与底座染料/地毯 8 色一致）。
pub const BLANKET_COLORS: usize = 8;

/// 流浪商人在场期间的持久化状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WanderingVisit {
    /// 商人生物编号。
    pub trader_id: u64,
    /// 两只被牵引的饰毯驮兽生物编号。
    pub escorts: [u64; 2],
    /// 商人的落脚格坐标。
    pub anchor: [Coord; 3],
    /// 生成时的游戏时刻（毫秒）。
    pub spawned_ms: u64,
    /// 离场时的游戏时刻（毫秒）。
    pub despawn_ms: u64,
    /// 两只驮兽饰毯颜色索引（`0..8`）。
    pub blanket_colors: [u8; 2],
    /// 本次携带的货单条目 ID。
    pub offers: Vec<String>,
    /// 本次拜访的成交记录。
    pub ledger: Ledger,
}

/// 一次生成的确定性规划结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnPlan {
    /// 商人生成格。
    pub trader_cell: [Coord; 3],
    /// 两只饰毯驮兽生成格。
    pub escort_cells: [[Coord; 3]; 2],
    /// 两只驮兽饰毯颜色索引。
    pub blanket_colors: [u8; 2],
    /// 离场游戏时刻（毫秒）。
    pub despawn_ms: u64,
    /// 携带的货单条目 ID。
    pub offers: Vec<String>,
}

/// 流浪商人的定期到访调度状态（随 `VillageState` 一起存档）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WanderingState {
    /// 下一次尝试出现的最早游戏时刻（毫秒）。
    #[serde(default)]
    pub next_spawn_ms: u64,
    /// 已到访次数（用作确定性选品与色号种子）。
    #[serde(default)]
    pub visit_index: u64,
    /// 当前在场的流浪商人及双驮兽；不在场时为 `None`。
    #[serde(default)]
    pub active: Option<WanderingVisit>,
}

impl WanderingState {
    /// 是否处于默认空状态。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 当前是否已到点可以生成新一轮流浪商人。
    pub const fn should_spawn(&self, now_ms: u64) -> bool {
        self.active.is_none() && now_ms >= self.next_spawn_ms
    }

    /// 当前在场商人是否已到离场时刻。
    pub fn is_expired(&self, now_ms: u64) -> bool {
        self.active.as_ref().is_some_and(|v| now_ms >= v.despawn_ms)
    }

    /// 登记本轮生成好的流浪商人及双驮兽，并安排下一轮最早出现时间。
    pub fn install(
        &mut self,
        trader_id: u64,
        escorts: [u64; 2],
        plan: &SpawnPlan,
        now_ms: u64,
        day_ms: u64,
    ) {
        let interval = day_ms.saturating_mul(WANDERER_INTERVAL_DAYS);
        self.visit_index = self.visit_index.saturating_add(1);
        self.next_spawn_ms = now_ms.saturating_add(interval);
        self.active = Some(WanderingVisit {
            trader_id,
            escorts,
            anchor: plan.trader_cell,
            spawned_ms: now_ms,
            despawn_ms: plan.despawn_ms,
            blanket_colors: plan.blanket_colors,
            offers: plan.offers.clone(),
            ledger: Ledger::default(),
        });
    }

    /// 清空当前在场拜访，返回需要卸载的 `(商人, [驮兽0, 驮兽1])`。
    pub fn clear(&mut self) -> Option<(u64, [u64; 2])> {
        self.active.take().map(|v| (v.trader_id, v.escorts))
    }

    /// 只读访问当前拜访记录。
    pub const fn active(&self) -> Option<&WanderingVisit> {
        self.active.as_ref()
    }

    /// 可变访问当前拜访记录。
    pub fn active_mut(&mut self) -> Option<&mut WanderingVisit> {
        self.active.as_mut()
    }
}

/// 根据世界种子、拜访序号和玩家脚位规划流浪商人、两只带饰毯驮兽与货单。
pub fn plan_spawn(
    seed: u64,
    visit_index: u64,
    player_cell: [Coord; 3],
    now_ms: u64,
    day_ms: u64,
    book: &OfferBook,
) -> SpawnPlan {
    let h = splitmix64(seed ^ visit_index.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    // 相对玩家偏移 6..=10 格（防止贴脸生成），使用 saturating 算术保护极端 Coord。
    let dist = coord(6 + (h % 5) as i32);
    let (dx, dz) = match (h >> 8) % 4 {
        0 => (dist, coord(((h >> 12) % 5) as i32 - 2)),
        1 => (-dist, coord(((h >> 12) % 5) as i32 - 2)),
        2 => (coord(((h >> 12) % 5) as i32 - 2), dist),
        _ => (coord(((h >> 12) % 5) as i32 - 2), -dist),
    };
    let trader_cell = [
        player_cell[0].saturating_add(dx),
        player_cell[1],
        player_cell[2].saturating_add(dz),
    ];
    let escort_cells = [
        [
            trader_cell[0].saturating_add(2),
            trader_cell[1],
            trader_cell[2],
        ],
        [
            trader_cell[0].saturating_sub(2),
            trader_cell[1],
            trader_cell[2],
        ],
    ];
    let c0 = ((h >> 16) as usize % BLANKET_COLORS) as u8;
    let c1 = (((h >> 24) as usize + 1 + usize::from(c0)) % BLANKET_COLORS) as u8;
    let offers = book.pick_wandering(h, WANDERER_SELL_PICKS, WANDERER_BUY_PICKS);
    SpawnPlan {
        trader_cell,
        escort_cells,
        blanket_colors: [c0, c1],
        despawn_ms: now_ms.saturating_add(day_ms.saturating_mul(WANDERER_STAY_DAYS)),
        offers,
    }
}

/// 计算饰毯驮兽被拴绳牵引时的一步目标毫米位置（不越出 [`LEASH_MAX_MM`]，纯 64 位 `Coord`）。
pub fn follow_step(
    trader_mm: [Coord; 3],
    beast_mm: [Coord; 3],
    slot: usize,
    dt_ms: u64,
) -> [Coord; 3] {
    if dt_ms == 0 {
        return beast_mm;
    }
    let side_offset = if slot == 0 { 1_600_i64 } else { -1_600_i64 };
    let target = [
        trader_mm[0].saturating_add(side_offset),
        trader_mm[1],
        trader_mm[2],
    ];
    let dist_sq = i128::from(gap_sq(beast_mm[0], trader_mm[0]))
        .saturating_add(i128::from(gap_sq(beast_mm[2], trader_mm[2])));
    let max_leash = (LEASH_MAX_MM as u128).saturating_mul(2);
    let max_sq = i128::from(LEASH_MAX_MM) * i128::from(LEASH_MAX_MM);
    let dx = i128::from(target[0]) - i128::from(beast_mm[0]);
    let dz = i128::from(target[2]) - i128::from(beast_mm[2]);
    // 超过拴绳最大距离或极端跨坐标时直接拉回近旁，先做轴向判界防止平方溢出。
    if dx.unsigned_abs() > max_leash
        || dz.unsigned_abs() > max_leash
        || dist_sq > max_sq.saturating_mul(4)
    {
        return target;
    }
    let target_sq = dx * dx + dz * dz;
    if target_sq <= 250_000 {
        return beast_mm;
    }
    let max_step = i128::from(PACK_BEAST_SPEED_MM_S) * i128::from(dt_ms) / 1_000;
    if max_step <= 0 {
        return beast_mm;
    }
    let dist = isqrt_u128(target_sq as u128) as i128;
    if dist <= max_step {
        return target;
    }
    let sx = (dx * max_step / dist) as Coord;
    let sz = (dz * max_step / dist) as Coord;
    [
        beast_mm[0].saturating_add(sx),
        beast_mm[1],
        beast_mm[2].saturating_add(sz),
    ]
}

fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = 1_u128 << (n.ilog2() / 2 + 1);
    loop {
        let y = (x + n / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}
