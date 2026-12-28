//! 从 `arrows` 拆出：`fly_arrows`、`arrows_stuck`、`release_stuck` 等。

use super::*;

impl CombatHost {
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
            let stays = arrow.tier != ArrowTier::Ball;
            if let Some(ShotEnd::Block { cell, .. }) = end.filter(|_| stays) {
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
