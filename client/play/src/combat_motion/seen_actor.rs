//! 从 `combat_motion` 拆出：`seen_actor`、`hit_feedback_with_flag`、`hit_feedback` 等。

use super::*;

impl VoxelGame {
    /// 生物 `id` 此刻画在哪；要在可能移除它的动作之前取。
    pub(crate) fn seen_actor(&self, id: u64) -> Option<ActorRenderInstance> {
        self.actor_instances(1.0).into_iter().find(|a| a.id == id)
    }

    /// 记录受击表现（不创建死亡残影；死亡残影须经 `mark_dying` 明确标记）。
    pub(crate) fn hit_feedback_with_flag(
        &mut self,
        id: u64,
        seen: Option<ActorRenderInstance>,
        trigger_hurt: bool,
    ) {
        let now = Instant::now();
        let pos = seen.as_ref().map(|a| a.pos);
        if trigger_hurt {
            self.dim.actors.motions.record_hurt(id, pos, false, now);
        }
    }

    /// 生物 `id` 挨了打（仅红闪与火花）。
    pub(crate) fn hit_feedback(&mut self, id: u64, seen: Option<ActorRenderInstance>) {
        self.hit_feedback_with_flag(id, seen, true);
    }

    /// 联机本地近战命中预测：立刻变红并记录待抵扣次数（不创建死亡残影）。
    pub(crate) fn predict_hurt_actor(&mut self, id: u64) {
        let now = Instant::now();
        let pos = self.seen_actor(id).map(|a| a.pos);
        self.dim.actors.motions.record_hurt(id, pos, true, now);
    }

    /// 每帧清理已过期的受击与动作条目，并为播完死亡动画的生物发射烟团事件。
    pub(crate) fn prune_motions(&mut self) {
        let smoke = self.dim.actors.motions.prune_at(Instant::now());
        for at in smoke {
            self.emit_actor_death_fx(at);
        }
    }

    /// 当前生物 `id` 的受击变红强度（`0.0..=1.0`），过期返回 `0.0`。
    pub fn actor_hurt(&self, id: u64) -> f32 {
        self.dim.actors.motions.hurt_at(id, Instant::now())
    }

    /// 取走自上次以来产生的全部生物受击表现事件（供命中火花等消费）。
    pub fn drain_hurt_events(&mut self) -> Vec<ActorHurtEvent> {
        self.dim.actors.motions.hurt_events.drain(..).collect()
    }

    #[cfg(test)]
    pub(crate) fn actor_is_flashing(&self, id: u64) -> bool {
        self.actor_hurt(id) > 0.0
    }

    /// 出手前扑的幅度。
    pub(crate) fn strike_tip(&self, id: u64) -> Tip {
        let t = self
            .dim
            .actors
            .motions
            .strikes
            .get(&id)
            .map(Instant::elapsed);
        let lean = t.filter(|t| *t < STRIKE).map_or(0.0, |t| {
            (t.as_secs_f32() / STRIKE.as_secs_f32() * PI).sin() * LUNGE
        });
        Tip {
            lean,
            ..Tip::default()
        }
    }

    /// 刚被打死、还在播放倒地下沉缩小动画的生物。
    pub(crate) fn falling_actors(&self) -> Vec<(ActorRenderInstance, Tip)> {
        self.dim
            .actors
            .motions
            .dying
            .falling_at(Instant::now(), |id| self.actor_record(id).is_some())
    }
}
