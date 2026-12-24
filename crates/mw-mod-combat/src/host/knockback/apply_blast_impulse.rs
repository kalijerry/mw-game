//! 从 `knockback` 拆出：`apply_blast_impulse`、`step_knockback`、`step_knockback_one`。

use super::*;

impl CombatHost {
    /// 对在世敌怪施加爆炸冲击波冲量（直接复用 `Hit.push` 与 `Hit.force`）。
    ///
    /// 返回需要写回台账的新位姿；抗性为 1 或无推力时返回 `None`。
    pub fn apply_blast_impulse(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: &ActorPose,
        push: [i32; 3],
        force: u16,
    ) -> Option<ActorPose> {
        self.adopt_default(now_ms, id, pose);
        if !self.view().enemies.contains_key(&id) {
            return None;
        }
        let impulse = blast_impulse(push, force, self.mob_resistance(id));
        if impulse == [0, 0, 0] {
            return None;
        }
        let next_vel = combine_knockback_vel(pose.vel_mm_s, impulse);
        let stun_until = now_ms.saturating_add(KNOCKBACK_STUN_MS);
        let track = self.kb.knocked.entry(id).or_insert(KnockbackTrack {
            at_ms: now_ms,
            stun_until_ms: stun_until,
        });
        track.at_ms = now_ms;
        track.stun_until_ms = track.stun_until_ms.max(stun_until);
        Some(ActorPose {
            vel_mm_s: next_vel,
            ..*pose
        })
    }

    /// 按固定游戏时间子步（[`KNOCKBACK_STEP_MS`]）推进所有击退中的敌怪。
    pub fn step_knockback(
        &mut self,
        now_ms: u64,
        mobs: &[(u64, ActorPose)],
        g: &dyn Ground,
    ) -> Vec<(u64, ActorPose)> {
        let mut out = Vec::new();
        for &(id, pose) in mobs {
            if let Some((next, _)) = self.step_knockback_one(now_ms, id, pose, g) {
                if next != pose {
                    out.push((id, next));
                }
            }
        }
        out
    }

    /// 推进单只击退中或悬空的敌怪；站稳且没在击退时返回 `None`，
    /// 否则返回 `(最新位姿, 是否仍需暂停 AI 移动)`。敌怪的下落只在这里结算。
    pub(in super::super) fn step_knockback_one(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: ActorPose,
        g: &dyn Ground,
    ) -> Option<(ActorPose, bool)> {
        if wet(&|p| g.cell(p), pose.pos_mm) {
            return Some(self.float_one(now_ms, id, pose, g));
        }
        let tops = |c: [Coord; 3]| g.cell(c).map(|cell| cell.blocks_mm());
        let mut track = match self.kb.knocked.get(&id) {
            Some(t) => *t,
            // 脚下空了（挖掉了地面、走下台阶、读档时正在半空）就接手，本步起下落。
            None if pose.vel_mm_s != [0; 3]
                || !on_ground(pose.pos_mm, MOB_SPEC.half_width_mm, &tops) =>
            {
                KnockbackTrack {
                    at_ms: now_ms.saturating_sub(KNOCKBACK_STEP_MS),
                    stun_until_ms: 0,
                }
            }
            None => return None,
        };
        let mut cur = pose;
        let mut grounded = false;
        let mut stepped_to = None;
        for at in knockback_steps(track.at_ms, now_ms) {
            let (pos_mm, vel_mm_s, on_floor) = step_knockback_body(
                cur.pos_mm,
                cur.vel_mm_s,
                MOB_SPEC.half_width_mm,
                MOB_SPEC.height_mm,
                KNOCKBACK_STEP_MS,
                tops,
            );
            cur = ActorPose {
                pos_mm,
                vel_mm_s,
                ..cur
            };
            grounded = on_floor;
            stepped_to = Some(at);
        }
        if let Some(at) = stepped_to {
            track.at_ms = at;
        }
        let resting = cur.vel_mm_s == [0, 0, 0] && (stepped_to.is_none() || grounded);
        let stunned = now_ms < track.stun_until_ms;
        if resting && !stunned {
            self.kb.knocked.remove(&id);
            return Some((cur, false));
        }
        self.kb.knocked.insert(id, track);
        Some((cur, stunned || cur.vel_mm_s != [0, 0, 0]))
    }
}
