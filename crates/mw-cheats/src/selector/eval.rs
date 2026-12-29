//! 目标选择器的确定性筛选、排序与截断求值逻辑。

use super::{SelectorArgs, SelectorKind, SelectorSort, StringFilter, TargetSelector};
use crate::GameMode;

/// 供选择器求值使用的只读实体快照。
#[derive(Clone, Debug, PartialEq)]
pub struct EntitySnapshot {
    /// 实体稳定唯一标识（玩家或非玩家实体均由宿主分配）。
    pub id: u64,
    /// 实体类型标识（例如 `"player"`、`"wolf"`）。
    pub entity_type: String,
    /// 是否为玩家实体。
    pub is_player: bool,
    /// 当前世界坐标 `[x, y, z]`。
    pub pos: [f64; 3],
    /// 实体携带的标签集合。
    pub tags: Vec<String>,
    /// 所属队伍名；`None` 表示无队伍。
    pub team: Option<String>,
    /// 玩家当前游戏模式；非玩家实体通常为 `None`。
    pub gamemode: Option<GameMode>,
    /// 该实体在各计分板目标下的分数 `(目标名, 分数)`。
    pub scores: Vec<(String, i64)>,
}

/// 选择器求值上下文。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectorContext {
    /// 执行参考点世界坐标 `[x, y, z]`。
    pub origin: [f64; 3],
    /// 执行者实体编号（供 `@s` 使用）；无执行者时为 `None`。
    pub sender_id: Option<u64>,
    /// 确定性随机种子（供 `@r` 与 `sort=random` 使用，不读墙钟）。
    pub seed: u64,
}

impl TargetSelector {
    /// 按给定上下文与实体列表执行确定性筛选、排序与截断。
    #[must_use]
    pub fn eval<'a>(
        &self,
        ctx: &SelectorContext,
        entities: &'a [EntitySnapshot],
    ) -> Vec<&'a EntitySnapshot> {
        let origin = [
            self.args.origin[0].unwrap_or(ctx.origin[0]),
            self.args.origin[1].unwrap_or(ctx.origin[1]),
            self.args.origin[2].unwrap_or(ctx.origin[2]),
        ];
        let mut matched: Vec<&'a EntitySnapshot> = entities
            .iter()
            .filter(|e| matches_kind(self.kind, ctx.sender_id, e))
            .filter(|e| matches_args(&self.args, origin, e))
            .collect();

        let sort = self.args.sort.unwrap_or(match self.kind {
            SelectorKind::Nearest => SelectorSort::Nearest,
            SelectorKind::Random => SelectorSort::Random,
            SelectorKind::AllPlayers | SelectorKind::SelfEntity | SelectorKind::AllEntities => {
                SelectorSort::Arbitrary
            }
        });
        sort_matches(&mut matched, sort, origin, ctx.seed);

        let limit = self.args.limit.or(match self.kind {
            SelectorKind::Nearest | SelectorKind::Random | SelectorKind::SelfEntity => Some(1),
            SelectorKind::AllPlayers | SelectorKind::AllEntities => None,
        });
        if let Some(n) = limit {
            matched.truncate(n);
        }
        matched
    }
}

fn matches_kind(kind: SelectorKind, sender_id: Option<u64>, entity: &EntitySnapshot) -> bool {
    match kind {
        SelectorKind::Nearest | SelectorKind::Random | SelectorKind::AllPlayers => entity.is_player,
        SelectorKind::SelfEntity => sender_id == Some(entity.id),
        SelectorKind::AllEntities => true,
    }
}

fn matches_args(args: &SelectorArgs, origin: [f64; 3], entity: &EntitySnapshot) -> bool {
    if let Some(ref f) = args.entity_type {
        if !f.matches_opt(Some(entity.entity_type.as_str())) {
            return false;
        }
    }
    if let Some(range) = args.distance {
        let d = dist(origin, entity.pos);
        if !range.contains(d) {
            return false;
        }
    }
    if !matches_volume(args.volume, origin, entity.pos) {
        return false;
    }
    for tag in &args.tags {
        if !matches_tags(tag, &entity.tags) {
            return false;
        }
    }
    if let Some(ref team) = args.team {
        if !team.matches_opt(entity.team.as_deref()) {
            return false;
        }
    }
    if let Some((mode, neg)) = args.gamemode {
        let hit = entity.gamemode == Some(mode);
        if neg == hit {
            return false;
        }
    }
    for sf in &args.scores {
        let Some(&(_, score)) = entity.scores.iter().find(|(k, _)| k == &sf.objective) else {
            return false;
        };
        if !sf.range.contains(score) {
            return false;
        }
    }
    true
}

fn matches_tags(filter: &StringFilter, tags: &[String]) -> bool {
    let hit = if filter.value.is_empty() {
        tags.is_empty()
    } else {
        tags.iter().any(|t| t == &filter.value)
    };
    if filter.negated {
        !hit
    } else {
        hit
    }
}

fn matches_volume(volume: [Option<f64>; 3], origin: [f64; 3], pos: [f64; 3]) -> bool {
    if volume.iter().all(Option::is_none) {
        return true;
    }
    for i in 0..3 {
        if let Some(d) = volume[i] {
            let (lo, hi) = if d >= 0.0 {
                (origin[i], origin[i] + d)
            } else {
                (origin[i] + d, origin[i])
            };
            if pos[i] < lo || pos[i] > hi {
                return false;
            }
        }
    }
    true
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn sort_matches(matched: &mut [&EntitySnapshot], sort: SelectorSort, origin: [f64; 3], seed: u64) {
    match sort {
        SelectorSort::Arbitrary => {}
        SelectorSort::Nearest => {
            matched.sort_by(|a, b| {
                dist(origin, a.pos)
                    .total_cmp(&dist(origin, b.pos))
                    .then_with(|| a.id.cmp(&b.id))
            });
        }
        SelectorSort::Furthest => {
            matched.sort_by(|a, b| {
                dist(origin, b.pos)
                    .total_cmp(&dist(origin, a.pos))
                    .then_with(|| a.id.cmp(&b.id))
            });
        }
        SelectorSort::Random => {
            matched.sort_by_key(|e| (splitmix64(seed ^ e.id), e.id));
        }
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
