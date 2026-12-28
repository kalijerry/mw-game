//! 从 `combat_motion` 拆出：`seen_actor`、`hit_feedback_with_flag`、`hit_feedback` 等。

use super::*;

impl VoxelGame {
    /// 生物 `id` 此刻画在哪；要在可能移除它的动作之前取。
    pub(crate) fn seen_actor(&self, id: u64) -> Option<ActorRenderInstance> {
        self.actor_instances_where(1.0, |m| m.id == id)
            .into_iter()
            .find(|a| a.id == id)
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

    /// 当前是否有尚未结束的出手前扑动作。
    pub(crate) fn has_strikes(&self) -> bool {
        !self.dim.actors.motions.strikes.is_empty()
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
        let mut falling = self
            .dim
            .actors
            .motions
            .dying
            .falling_at(Instant::now(), |id| self.actor_record(id).is_some());
        // 守卫的倒下由它自己的造型播。
        falling.retain(|(a, _)| !Self::is_warden(a) && !Self::is_sentinel(a));
        falling
    }
}
