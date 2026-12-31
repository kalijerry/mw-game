//! 纯底座生态的规格表、24/32/128 格刷新/退场球与幼体/喂食判定纯规则。
//! 全程使用 64 位 [`Coord`] 与 `i128` 整数距离平方，不依赖浮点或墙钟。

use super::super::base_ecology::{
    accepts_breed_item, mix64, night_mob_spec, passive_animal_spec, PassiveAnimalSpec,
};
use mw_runtime::{ActorSpec, Residency};
use mw_world::Coord;

/// 距离玩家至少 24 格（24_000 毫米）才允许自然刷出新生物。
pub(in crate::authority) const SPAWN_MIN_DIST_MM: Coord = 24_000;
/// 超过 32 格（32_000 毫米）的临时敌怪在空闲后进入概率退场判定。
pub(in crate::authority) const DESPAWN_SOFT_DIST_MM: Coord = 32_000;
/// 超过 128 格（128_000 毫米）的未受保护临时生物立即退场。
pub(in crate::authority) const DESPAWN_HARD_DIST_MM: Coord = 128_000;
/// 单维度纯底座夜间敌怪自然刷怪上限。
pub(in crate::authority) const MAX_BASE_NIGHT_MOBS: usize = 24;
/// 单维度纯底座被动动物自然刷怪上限。
pub(in crate::authority) const MAX_BASE_PASSIVE_ANIMALS: usize = 12;
/// 自然刷怪与软退场检查间隔（游戏毫秒）。
pub(in crate::authority) const SPAWN_INTERVAL_MS: u64 = 5_000;
/// 32 格软退场前要求远离玩家的最小游戏时间（毫秒）。
pub(in crate::authority) const SOFT_DESPAWN_IDLE_MS: u64 = 30_000;
/// 配对繁殖搜索半径（毫米）。
pub(in crate::authority) const BREED_RADIUS_MM: Coord = 6_000;
/// 拴绳牵引或拴系栅栏的最大松弛半径（毫米）。
pub(in crate::authority) const LEASH_MAX_DIST_MM: Coord = 8_000;
/// 玩家喂食后保持发情状态的最长等待窗口（毫秒）。
pub(in crate::authority) const LOVE_WINDOW_MS: u64 = 30_000;
/// 命名牌最长字符数（UTF-8 字符）。
pub(in crate::authority) const MAX_NAME_TAG_CHARS: usize = 32;
/// 停长金花物品键名（右键幼体永久暂停成长）。
pub(in crate::authority) const STASIS_BLOOM_ITEM: &str = "stasis_bloom";
/// 命名牌物品键名（命名并转为常驻保护）。
pub(in crate::authority) const NAME_TAG_ITEM: &str = "name_tag";
/// 拴绳物品键名（牵引生物或拴系栅栏）。
pub(in crate::authority) const LEASH_ITEM: &str = "leash";
/// 空桶物品键名（从牛挤奶）。
pub(in crate::authority) const EMPTY_BUCKET_ITEM: &str = "bucket";
/// 牛奶桶物品键名。
pub(in crate::authority) const MILK_BUCKET_ITEM: &str = "milk_bucket";
/// 剪刀物品键名（剪羊毛）。
pub(in crate::authority) const SHEARS_ITEM: &str = "shears";
/// 可投掷雪球物品键名。
pub(in crate::authority) const SNOWBALL_ITEM: &str = "snowball";
/// 鸡蛋物品键名（鸡定时产出，投掷有 1/8 概率孵出幼鸡）。
pub(in crate::authority) const EGG_ITEM: &str = "egg";
pub(in crate::authority) use super::wool::{
    cloth_item_for_wool, egg_lay_interval_ms, spawn_wool_color, SHEEP_REGROW_MS,
};
#[cfg(test)]
pub(in crate::authority) use super::wool::{EGG_LAY_MIN_MS, EGG_LAY_SPAN_MS};

/// 纯底座 7 种生态生物的碰撞规格表（按种类键名字典序登记）。
pub(in crate::authority) const BASE_ECOLOGY_SPECS: [(&str, ActorSpec); 7] = [
    (
        "base:bone_archer",
        ActorSpec {
            half_width_mm: 320,
            height_mm: 1_900,
            speed_mm_s: 2_400,
            residency: Residency::Ephemeral,
        },
    ),
    (
        "base:farm_fowl",
        ActorSpec {
            half_width_mm: 240,
            height_mm: 700,
            speed_mm_s: 2_100,
            residency: Residency::Persistent,
        },
    ),
    (
        "base:meadow_cow",
        ActorSpec {
            half_width_mm: 450,
            height_mm: 1_400,
            speed_mm_s: 1_900,
            residency: Residency::Persistent,
        },
    ),
    (
        "base:meadow_sheep",
        ActorSpec {
            half_width_mm: 450,
            height_mm: 1_250,
            speed_mm_s: 2_000,
            residency: Residency::Persistent,
        },
    ),
    (
        "base:night_stalker",
        ActorSpec {
            half_width_mm: 350,
            height_mm: 1_900,
            speed_mm_s: 2_800,
            residency: Residency::Ephemeral,
        },
    ),
    (
        "base:ridge_boar",
        ActorSpec {
            half_width_mm: 450,
            height_mm: 950,
            speed_mm_s: 2_200,
            residency: Residency::Persistent,
        },
    ),
    (
        "base:spark_burst",
        ActorSpec {
            half_width_mm: 350,
            height_mm: 1_700,
            speed_mm_s: 2_600,
            residency: Residency::Ephemeral,
        },
    ),
];

/// 按种类名判定是否为纯底座夜间敌怪。
pub(in crate::authority) fn is_base_night_mob(kind: &str) -> bool {
    night_mob_spec(kind).is_some()
}

/// 按种类名判定是否为纯底座被动动物。
pub(in crate::authority) fn is_base_passive_animal(kind: &str) -> bool {
    passive_animal_spec(kind).is_some()
}

/// 按种类名判定是否属于纯底座生态生物（敌怪或被动动物）。
pub(in crate::authority) fn is_base_ecology_kind(kind: &str) -> bool {
    is_base_night_mob(kind) || is_base_passive_animal(kind)
}

/// 查取纯底座生态生物的成年碰撞规格。
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::authority) fn base_actor_spec(kind: &str) -> Option<ActorSpec> {
    BASE_ECOLOGY_SPECS
        .iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, spec)| *spec)
}

/// 按成年规格推导幼体碰撞规格（半尺寸且设安全下限）。
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::authority) fn baby_spec(adult: ActorSpec) -> ActorSpec {
    ActorSpec {
        half_width_mm: (adult.half_width_mm / 2).max(150),
        height_mm: (adult.height_mm / 2).max(300),
        speed_mm_s: adult.speed_mm_s,
        residency: adult.residency,
    }
}

/// 匹配被动动物喂食/繁殖物品：兼容原始 `base:*` 键名、去掉前缀的短键与基础沙盒等效物。
pub(in crate::authority) fn accepts_base_breed_item(
    spec: &PassiveAnimalSpec,
    item_key: &str,
) -> bool {
    let bare = item_key.strip_prefix("base:").unwrap_or(item_key);
    let prefixed = format!("base:{bare}");
    if accepts_breed_item(spec, item_key) || accepts_breed_item(spec, &prefixed) {
        return true;
    }
    match spec.kind {
        "base:meadow_cow" | "base:meadow_sheep" => matches!(bare, "produce_wheat" | "wheat"),
        "base:ridge_boar" => matches!(bare, "berry" | "produce_carrot" | "produce_potato"),
        "base:farm_fowl" => matches!(bare, "seed_wheat" | "wheat_seed"),
        _ => false,
    }
}

/// 溢出安全的 64 位 [`Coord`] 三维毫米距离平方。
pub(in crate::authority) fn dist_sq_mm(a: [Coord; 3], b: [Coord; 3]) -> i128 {
    let dx = i128::from(a[0]) - i128::from(b[0]);
    let dy = i128::from(a[1]) - i128::from(b[1]);
    let dz = i128::from(a[2]) - i128::from(b[2]);
    dx * dx + dy * dy + dz * dz
}

/// 溢出安全的 64 位 [`Coord`] 水平 XZ 距离平方。
pub(in crate::authority) fn dist_sq_xz_mm(a: [Coord; 3], b: [Coord; 3]) -> i128 {
    let dx = i128::from(a[0]) - i128::from(b[0]);
    let dz = i128::from(a[2]) - i128::from(b[2]);
    dx * dx + dz * dz
}

/// 校验刷怪点是否处于 24 格外且至少距离一名在线玩家不超过 128 格。
pub(in crate::authority) fn spawn_distance_ok(
    pos_mm: [Coord; 3],
    players_mm: &[[Coord; 3]],
) -> bool {
    if players_mm.is_empty() {
        return false;
    }
    let min_sq = i128::from(SPAWN_MIN_DIST_MM) * i128::from(SPAWN_MIN_DIST_MM);
    let max_sq = i128::from(DESPAWN_HARD_DIST_MM) * i128::from(DESPAWN_HARD_DIST_MM);
    let mut within_outer = false;
    for &player in players_mm {
        let d2 = dist_sq_mm(pos_mm, player);
        if d2 < min_sq {
            return false;
        }
        if d2 <= max_sq {
            within_outer = true;
        }
    }
    within_outer
}

/// 生物退场球判定结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::authority) enum DespawnDecision {
    /// 保留在世界内。
    Keep,
    /// 处于 32..=128 格区间，空闲后按确定性概率退场。
    SoftRoll,
    /// 超过 128 格，立即退场。
    HardDespawn,
}

/// 按最近玩家距离与保护状态计算 32/128 格退场判定。
pub(in crate::authority) fn despawn_decision(
    pos_mm: [Coord; 3],
    players_mm: &[[Coord; 3]],
    protected: bool,
) -> DespawnDecision {
    if protected || players_mm.is_empty() {
        return DespawnDecision::Keep;
    }
    let nearest_sq = players_mm
        .iter()
        .map(|&p| dist_sq_mm(pos_mm, p))
        .min()
        .unwrap_or(0);
    let hard_sq = i128::from(DESPAWN_HARD_DIST_MM) * i128::from(DESPAWN_HARD_DIST_MM);
    let soft_sq = i128::from(DESPAWN_SOFT_DIST_MM) * i128::from(DESPAWN_SOFT_DIST_MM);
    if nearest_sq > hard_sq {
        DespawnDecision::HardDespawn
    } else if nearest_sq > soft_sq {
        DespawnDecision::SoftRoll
    } else {
        DespawnDecision::Keep
    }
}

/// 32 格软退场确定性掷骰：空闲达 30 秒后按固定哈希给出约 1/8 退场率。
pub(in crate::authority) fn should_soft_despawn(
    seed: u64,
    id: u64,
    now_ms: u64,
    idle_ms: u64,
) -> bool {
    if idle_ms < SOFT_DESPAWN_IDLE_MS {
        return false;
    }
    let slot = now_ms / SPAWN_INTERVAL_MS;
    let h = mix64(seed ^ mix64(id) ^ mix64(slot.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
    h.is_multiple_of(8)
}

/// 返回纯底座夜间敌怪与被动动物全部稳定种类键名。
#[cfg(test)]
pub(in crate::authority) fn all_kind_names() -> Vec<&'static str> {
    use super::super::base_ecology::{NIGHT_MOBS, PASSIVE_ANIMALS};
    NIGHT_MOBS
        .iter()
        .map(|s| s.kind)
        .chain(PASSIVE_ANIMALS.iter().map(|s| s.kind))
        .collect()
}
