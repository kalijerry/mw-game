//! 推进之后的结算：冲击波对玩家和生物的伤害与推力。

use crate::pack_ctx::{PackEvent, PendingDamage};
use crate::VoxelGame;
use glam::Vec3;
use mw_mod_actors::ActorsRead;
use mw_mod_blast::Hit;
use mw_player::cell_at;
use mw_vitals::DamageSource;

/// 单次及叠加击退速度上限（米/秒），防止多源连续命中把玩家推出过远。
pub(crate) const MAX_KNOCKBACK_SPEED: f32 = 18.0;

/// 向玩家速度施加受击击退：水平方向累加，竖直向上取较大值，并将击退后的速度限幅。
pub(crate) fn apply_player_knockback(vel: &mut Vec3, kb: Vec3) {
    if kb.length_squared() <= 1e-8 {
        return;
    }
    let capped = if kb.length() > MAX_KNOCKBACK_SPEED {
        kb.normalize() * MAX_KNOCKBACK_SPEED
    } else {
        kb
    };
    vel.x += capped.x;
    vel.z += capped.z;
    if capped.y > 0.0 {
        vel.y = vel.y.max(capped.y);
    } else {
        vel.y += capped.y;
    }
    let speed = vel.length();
    if speed > MAX_KNOCKBACK_SPEED {
        *vel *= MAX_KNOCKBACK_SPEED / speed;
    }
}

/// 被推开的速度，单位米每秒；总带一点向上，贴地也推得动。
fn shove(hit: Hit) -> Vec3 {
    let dir = Vec3::from_array(hit.push.map(|v| v as f32)).normalize_or_zero();
    let speed = (f32::from(hit.force) / 6.0).min(MAX_KNOCKBACK_SPEED);
    (dir + Vec3::Y * 0.35).normalize_or_zero() * speed
}

impl VoxelGame {
    /// 推进之后结算：先是玩法包排入的伤害与击退，再是冲击波对玩家和生物的伤害与推力。
    pub(crate) fn settle_damage(&mut self, pending: Vec<PendingDamage>) {
        for d in pending {
            if let Some(hit) = self.apply_damage(d.source, d.amount) {
                if let Some(from) = d.attacker_pos {
                    self.fx.last_hurt_from = Some(from);
                }
                if !hit.died && d.knockback_mm_s != [0; 3] {
                    let reduced = self.life.armor.reduce_knockback_f32(d.knockback_m_s());
                    apply_player_knockback(&mut self.player.body.vel, Vec3::from_array(reduced));
                }
            }
        }
        let blast = &mut self.dim.physics.blast;
        let body = self.player.body.pos + glam::DVec3::Y * 0.9;
        let cell = cell_at(body).to_array();
        let hit = blast.state.expose(&mut blast.player, cell);
        blast.struck.clear();
        for rec in self.dim.actors.domain.book().active() {
            let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
            let seen = blast.actors.entry(rec.id).or_default();
            if let Some(hit) = blast
                .state
                .expose(seen, at)
                .filter(|h| h.damage > 0 || h.force > 0)
            {
                blast.struck.push(PackEvent::Blasted {
                    actor_id: rec.id,
                    damage: hit.damage,
                    push: hit.push,
                    force: hit.force,
                });
            }
        }
        blast.state.close_round();
        if blast.state.is_idle() {
            blast.actors.clear();
        }
        if let Some(hit) = hit {
            let push = shove(hit).to_array();
            self.player.body.vel += Vec3::from_array(self.life.armor.reduce_knockback_f32(push));
            if hit.damage > 0
                && self
                    .apply_damage(DamageSource::Explosion, hit.damage)
                    .is_some()
            {
                let dir = Vec3::from_array(hit.push.map(|v| v as f32)).normalize_or_zero();
                if dir.length_squared() > 1e-6 {
                    let src = (body - (dir * 2.0).as_dvec3()).to_array();
                    self.fx.last_hurt_from = Some(src);
                }
            }
        }
    }
}
