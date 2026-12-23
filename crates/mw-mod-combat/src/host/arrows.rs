//! 在飞的箭：出手间隔、逐步飞行和射中敌怪的结算。弹道在 [`mw_combat::projectile`]。
//!
//! 宿主不读世界：挡箭的方块和可以射中的生物由引擎给。箭不入存档，关档时还在天上的就没了。

use super::driver::{CombatHost, Strike};
use mw_combat::projectile::{
    release, ArrowTier, Launcher, Shot, ShotEnd, ShotTarget, CROSSBOW_LOAD_MS,
};
use mw_runtime::{ActorPose, ActorSpec, Coord, Residency};
use std::collections::BTreeMap;

/// 飞着的箭在生物台账里的种类名。
pub const ARROW_KIND: &str = "base:shot_arrow";
/// 弓的物品名。
pub const BOW_ITEM: &str = "bow";
/// 弩的物品名。
pub const CROSSBOW_ITEM: &str = "crossbow";
/// 弓两次出手的最短间隔（毫秒）。
const BOW_REPEAT_MS: u64 = 300;
/// 射中敌怪时的推力，单位同爆炸冲击波。
const ARROW_PUSH_FORCE: u16 = 24;

/// 飞着的箭的规格：很小的一块，位置由本模块逐步写。
pub const ARROW_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 60,
    height_mm: 120,
    speed_mm_s: 0,
    residency: Residency::Ephemeral,
};

/// 手持物是哪种发射器。
pub fn launcher_of(item: &str) -> Option<Launcher> {
    match item {
        BOW_ITEM => Some(Launcher::Bow),
        CROSSBOW_ITEM => Some(Launcher::Crossbow),
        _ => None,
    }
}

/// 箭的物品名，从好到差排。
pub const ARROW_ITEMS: [(&str, ArrowTier); 3] = [
    ("arrow_steel", ArrowTier::Steel),
    ("arrow_bronze", ArrowTier::Bronze),
    ("arrow_flint", ArrowTier::Flint),
];

/// 物品是哪一档箭。
pub fn arrow_of(item: &str) -> Option<ArrowTier> {
    ARROW_ITEMS.iter().find(|a| a.0 == item).map(|a| a.1)
}

/// 这一档箭的物品名，落地回收用。
pub fn arrow_item(tier: ArrowTier) -> &'static str {
    ARROW_ITEMS
        .iter()
        .find(|a| a.1 == tier)
        .map_or("arrow_flint", |a| a.0)
}

/// 一支在飞的箭。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrow {
    /// 弹道。
    pub shot: Shot,
    /// 射手的玩家键。
    pub owner: u64,
    /// 材料档。
    pub tier: ArrowTier,
    /// 射中造成的伤害。
    pub damage: u32,
}

/// 一支箭这一步的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flight {
    /// 台账编号。
    pub actor_id: u64,
    /// 要写回台账的位姿。
    pub pose: ActorPose,
    /// 飞完了就带着原因，引擎移除这只箭。
    pub end: Option<ShotEnd>,
    /// 这支箭。
    pub arrow: Arrow,
}

/// 插在方块上的箭留多久，到时变成掉落物。
const STUCK_MS: u64 = 60_000;
/// 刚插上的这段时间不让捡，看得见箭落在哪。
const PICK_AFTER_MS: u64 = 1_000;
/// 走到多近就把箭拔下来。
const PICK_MM: Coord = 1_500;
/// 最多同时插着几支，再多就先收最早的。
const STUCK_LIMIT: usize = 64;

/// 插在方块上的一支箭。
#[derive(Clone, Copy, Debug)]
struct Stuck {
    arrow: Arrow,
    cell: [Coord; 3],
    age_ms: u64,
}

/// 宿主持有的箭与出手计时。
#[derive(Clone, Debug, Default)]
pub struct Volley {
    flying: BTreeMap<u64, Arrow>,
    stuck: BTreeMap<u64, Stuck>,
    ready_at: BTreeMap<u64, u64>,
}

/// 台账里的一个生物作为靶子的盒子。
pub fn shot_target(id: u64, pose: &ActorPose, spec: &ActorSpec) -> ShotTarget {
    let [x, y, z] = pose.pos_mm;
    let half = spec.half_width_mm as Coord;
    ShotTarget {
        id,
        min_mm: [x - half, y, z - half],
        max_mm: [x + half, y + spec.height_mm as Coord, z + half],
    }
}

/// 箭头位置和速度换成台账位姿：台账记脚底，箭头在盒子中间。
fn pose_of(shot: &Shot) -> ActorPose {
    let mut pos_mm: [Coord; 3] = shot.pos_mm;
    pos_mm[1] -= (ARROW_SPEC.height_mm / 2) as Coord;
    let vel_mm_s = shot.vel_mm_s.map(|v| v as i32);
    let yaw = (f64::from(vel_mm_s[0])
        .atan2(f64::from(vel_mm_s[2]))
        .to_degrees()
        + 360.0)
        % 360.0;
    ActorPose {
        pos_mm,
        vel_mm_s,
        yaw_mdeg: (yaw * 1_000.0) as i32,
    }
}

impl CombatHost {
    /// 玩家出手：查间隔，够力就返回箭和它的初始位姿，引擎生成台账个体后交给 [`Self::track_arrow`]。
    ///
    /// `held_ms` 是弓拉了多久或弩上了多久弦。弩两次出手至少隔一次上弦的时间。
    #[allow(clippy::too_many_arguments)]
    pub fn loose(
        &mut self,
        now_ms: u64,
        owner: u64,
        launcher: Launcher,
        tier: ArrowTier,
        held_ms: u64,
        eye_mm: [Coord; 3],
        dir: [i64; 3],
    ) -> Option<(Arrow, ActorPose)> {
        if self
            .arrows
            .ready_at
            .get(&owner)
            .is_some_and(|&at| now_ms < at)
        {
            return None;
        }
        let (speed, damage) = release(launcher, tier, held_ms)?;
        let repeat = match launcher {
            Launcher::Bow => BOW_REPEAT_MS,
            Launcher::Crossbow => CROSSBOW_LOAD_MS,
        };
        self.arrows.ready_at.insert(owner, now_ms + repeat);
        let shot = Shot::new(eye_mm, dir, speed);
        let arrow = Arrow {
            shot,
            owner,
            tier,
            damage,
        };
        Some((arrow, pose_of(&shot)))
    }

    /// 记下台账里编号为 `actor_id` 的这支箭。
    pub fn track_arrow(&mut self, actor_id: u64, arrow: Arrow) {
        self.arrows.flying.insert(actor_id, arrow);
    }

    /// 台账里编号为 `actor_id` 的个体是不是宿主管着的箭，飞着的或插着的。
    pub fn tracks_arrow(&self, actor_id: u64) -> bool {
        self.arrows.flying.contains_key(&actor_id) || self.arrows.stuck.contains_key(&actor_id)
    }

    /// 有没有箭在飞；没有时引擎不用收集目标。
    pub fn arrows_in_flight(&self) -> bool {
        !self.arrows.flying.is_empty()
    }

    /// 所有箭飞 `dt_ms`。射进方块的留在原地，引擎保留它的个体；别的结束引擎移除个体。
    pub fn fly_arrows(
        &mut self,
        dt_ms: u64,
        solid: &dyn Fn([Coord; 3]) -> bool,
        targets: &[ShotTarget],
    ) -> Vec<Flight> {
        let mut out = Vec::new();
        let stuck = &mut self.arrows.stuck;
        self.arrows.flying.retain(|&actor_id, arrow| {
            let end = arrow.shot.advance(dt_ms, solid, targets);
            out.push(Flight {
                actor_id,
                pose: pose_of(&arrow.shot),
                end,
                arrow: *arrow,
            });
            if let Some(ShotEnd::Block { cell, .. }) = end {
                let age_ms = 0;
                let arrow = *arrow;
                stuck.insert(
                    actor_id,
                    Stuck {
                        arrow,
                        cell,
                        age_ms,
                    },
                );
            }
            end.is_none()
        });
        out
    }

    /// 有没有插着的箭。
    pub fn arrows_stuck(&self) -> bool {
        !self.arrows.stuck.is_empty()
    }

    /// 插着的箭过了 `dt_ms`。返回该收走的：有人走到跟前、插着的方块没了、放得太久或太多。
    /// 引擎移除个体，在箭的位置掉出一支箭。
    pub fn release_stuck(
        &mut self,
        dt_ms: u64,
        solid: &dyn Fn([Coord; 3]) -> bool,
        feet_mm: &[[Coord; 3]],
    ) -> Vec<(u64, Arrow)> {
        for s in self.arrows.stuck.values_mut() {
            s.age_ms = s.age_ms.saturating_add(dt_ms);
        }
        let mut over = self.arrows.stuck.len().saturating_sub(STUCK_LIMIT);
        let mut oldest: Vec<(u64, u64)> = self
            .arrows
            .stuck
            .iter()
            .map(|(&id, s)| (s.age_ms, id))
            .collect();
        oldest.sort_unstable_by(|a, b| b.cmp(a));
        let mut out = Vec::new();
        for (age, id) in oldest {
            let Some(s) = self.arrows.stuck.get(&id) else {
                continue;
            };
            let near = |feet: &[Coord; 3]| {
                (0..3).all(|i| feet[i].abs_diff(s.arrow.shot.pos_mm[i]) <= PICK_MM as _)
            };
            if over > 0
                || age >= STUCK_MS
                || !solid(s.cell)
                || age >= PICK_AFTER_MS && feet_mm.iter().any(near)
            {
                over = over.saturating_sub(1);
                out.push((id, s.arrow));
                self.arrows.stuck.remove(&id);
            }
        }
        out
    }

    /// 箭射中敌怪：扣血，没倒下就顺着箭的方向推一下。返回结果与推开后的位姿。
    pub fn arrow_strike(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: &ActorPose,
        arrow: &Arrow,
    ) -> (Strike, Option<ActorPose>) {
        let strike = self.hurt(now_ms, id, pose, arrow.damage);
        let pushed = (strike == Strike::Hit)
            .then(|| {
                let v = arrow.shot.vel_mm_s;
                let push = [v[0] as i32, 0, v[2] as i32];
                self.apply_blast_impulse(now_ms, id, pose, push, ARROW_PUSH_FORCE)
            })
            .flatten();
        (strike, pushed)
    }
}
