//! 炽隙守卫可达性筛选、临时跳过表与近战交战逻辑。

use super::bridge_progress::{horiz_dist_from_cell, BRIDGE_ARRIVE_HORIZ};
use super::common::{eat_if_hurt, equip_best_weapon};
use crate::bot::{Bot, Stuck};
use glam::{DVec3, Vec3};
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

/// 炽隙维度高架桥安全高度（低于穹顶、高于岩浆海）。
pub(super) const BRIDGE_Y: Coord = 46;
/// 炽隙守卫近战判定与追击切换距离（三维格距）。
pub(super) const SENTINEL_ATTACK_RANGE: f32 = 4.8;
/// 不可达守卫的冷却跳过时长（游戏秒）。
pub(super) const SENTINEL_SKIP_SECS: f64 = 30.0;

/// 候选炽隙守卫信息。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SentinelCand {
    pub(super) id: u64,
    pub(super) pos: DVec3,
    pub(super) height: f32,
    pub(super) dist: f32,
}

#[derive(Clone, Copy, Debug)]
struct SkippedSentinel {
    until: f64,
    pos: DVec3,
}

/// 记录因高差过大或搭桥受阻而暂时跳过的守卫 `id`。
#[derive(Default)]
pub(super) struct SentinelSkipList {
    entries: BTreeMap<u64, SkippedSentinel>,
    total_skipped: u64,
    last: Option<(DVec3, f64)>,
}

impl SentinelSkipList {
    /// 标记某只守卫暂时不可达；若为新跳过则输出坐标与高差。
    pub(super) fn mark(&mut self, id: u64, pos: DVec3, me: DVec3, now: f64) {
        let already = self.entries.get(&id).is_some_and(|e| now < e.until);
        let vert_gap = pos.y - me.y;
        self.entries.insert(
            id,
            SkippedSentinel {
                until: now + SENTINEL_SKIP_SECS,
                pos,
            },
        );
        self.last = Some((pos, vert_gap));
        if !already {
            self.total_skipped += 1;
            let horiz = (pos.x - me.x).hypot(pos.z - me.z);
            eprintln!(
                "    [炽隙守卫] 跳过不可达目标 id={id} ({:.3},{:.3},{:.3})，当前 ({:.3},{:.3},{:.3})，水平 {:.3}，高差 {:.3}",
                pos.x, pos.y, pos.z, me.x, me.y, me.z, horiz, vert_gap
            );
        }
    }

    fn is_active(&mut self, cand: &SentinelCand, now: f64, bridge_y: Coord) -> bool {
        let Some(&entry) = self.entries.get(&cand.id) else {
            return false;
        };
        let moved_into_band = (cand.pos.y - bridge_y as f64).abs()
            <= f64::from(SENTINEL_ATTACK_RANGE)
            && (cand.pos.y - entry.pos.y).abs() > 1.0;
        if now >= entry.until || moved_into_band {
            self.entries.remove(&cand.id);
            return false;
        }
        true
    }

    /// 供探测耗尽报错时附带最近一次跳过目标的位置与高差。
    pub(super) fn summary(&self, me: Vec3) -> String {
        let Some((pos, gap)) = self.last else {
            return String::new();
        };
        format!(
            "（跳过不可达守卫 {} 次，最近目标 {:.3},{:.3},{:.3}，高差 {gap:.3}，当前 {:.3},{:.3},{:.3}）",
            self.total_skipped, pos.x, pos.y, pos.z, me.x, me.y, me.z
        )
    }
}

/// 判断在桥高 `bridge_y` 水平追击时，该守卫是否已不可达。
///
/// 若已在攻击距离内则始终可达；若仍在攻击距离外且满足以下任一条件，则不可达：
/// 1. 相对桥面高度差大于攻击距离，即使水平走到正上方/正下方也够不到；
/// 2. 已进入搭桥水平到达半径内，但三维距离仍超出攻击距离。
pub(super) fn sentinel_unreachable_from_bridge(
    cell: BlockPos,
    pos: DVec3,
    dist_3d: f32,
    bridge_y: Coord,
) -> bool {
    if dist_3d <= SENTINEL_ATTACK_RANGE {
        return false;
    }
    if (pos.y - bridge_y as f64).abs() > f64::from(SENTINEL_ATTACK_RANGE) {
        return true;
    }
    horiz_dist_from_cell(cell, pos.as_vec3()) < BRIDGE_ARRIVE_HORIZ
}

/// 按距离从近到远选出首只可达且未处于跳过冷却中的守卫，并自动标记高差/水平到达不可达的目标。
pub(super) fn select_sentinel(
    mut cands: Vec<SentinelCand>,
    me: DVec3,
    cell: BlockPos,
    bridge_y: Coord,
    now: f64,
    skip: &mut SentinelSkipList,
) -> Option<SentinelCand> {
    cands.sort_by(|a, b| a.dist.total_cmp(&b.dist));
    for cand in cands {
        if cand.dist <= SENTINEL_ATTACK_RANGE {
            return Some(cand);
        }
        if skip.is_active(&cand, now, bridge_y) {
            continue;
        }
        if sentinel_unreachable_from_bridge(cell, cand.pos, cand.dist, bridge_y) {
            skip.mark(cand.id, cand.pos, me, now);
            continue;
        }
        return Some(cand);
    }
    None
}

/// 从已同步实体中选取最近的可达 `base:rift_sentinel`。
pub(super) fn pick_sentinel(
    bot: &Bot,
    skip: &mut SentinelSkipList,
    bridge_y: Coord,
) -> Option<SentinelCand> {
    let me = bot.feet().as_dvec3();
    let cands = bot
        .game
        .actor_instances(1.0)
        .into_iter()
        .filter(|a| a.kind_name == "base:rift_sentinel")
        .map(|a| {
            let pos = DVec3::from(a.pos);
            SentinelCand {
                id: a.id,
                pos,
                height: a.height,
                dist: (pos - me).length() as f32,
            }
        })
        .collect();
    select_sentinel(cands, me, bot.cell(), bridge_y, bot.diary.all.total(), skip)
}

fn find_sentinel_by_id(bot: &Bot, id: u64) -> Option<(Vec3, f32, f32)> {
    let me = bot.feet().as_dvec3();
    bot.game
        .actor_instances(1.0)
        .into_iter()
        .find(|a| a.id == id && a.kind_name == "base:rift_sentinel")
        .map(|a| {
            let pos = DVec3::from(a.pos);
            (pos.as_vec3(), a.height, (pos - me).length() as f32)
        })
}

/// 与指定 `id` 的炽隙守卫近战周旋，目标消失、远离或高差失联即返回上层重选。
pub(super) fn fight_sentinel(
    bot: &mut Bot,
    target_id: u64,
    pos: Vec3,
    height: f32,
) -> Result<(), Stuck> {
    let prev = bot.in_fight;
    bot.in_fight = true;
    equip_best_weapon(bot);
    for _ in 0..80 {
        let Some((cur_pos, cur_h, dist)) = find_sentinel_by_id(bot, target_id) else {
            break;
        };
        if sentinel_unreachable_from_bridge(bot.cell(), cur_pos.as_dvec3(), dist, BRIDGE_Y) {
            break;
        }
        if bot.health < 14 && bot.have("berry") > 0 {
            eat_if_hurt(bot);
            equip_best_weapon(bot);
        }
        let aim = cur_pos + Vec3::Y * (cur_h * 0.6).max(height * 0.5);
        let mut inp = FrameInput {
            mouse_delta: bot.turn_to(aim).0,
            attack_held: dist < SENTINEL_ATTACK_RANGE,
            ..FrameInput::default()
        };
        inp.movement.forward = if dist > 4.2 {
            0.8
        } else if dist < 3.4 {
            -0.8
        } else {
            0.0
        };
        inp.movement.sneak = true;
        bot.tick(inp);
        if dist > 6.0 && (cur_pos - pos).length() > 4.0 {
            break;
        }
    }
    bot.await_server();
    bot.in_fight = prev;
    Ok(())
}
