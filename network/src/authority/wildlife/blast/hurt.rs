//! 冲击波对在线玩家与敌怪的伤害和击退推力，规则与单机相同。

use super::Group;
use crate::authority::death_commit::HurtImpact;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::Wildlife;
use anyhow::Result;
use mw_mod_actors::ActorsRead;
use mw_mod_blast::{Hit, Pos};
use mw_mod_player::Mode;
use mw_mod_vitals::DamageSource;
use mw_world::{coord, Coord};

/// 与单机 `shove` 一致的冲击波推力速度（毫米每秒）。
fn blast_player_kb(push: [i32; 3], force: u16) -> [i32; 3] {
    if force == 0 {
        return [0; 3];
    }
    let p = push.map(|v| v as f32);
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let mut dir = if len > 0.0 {
        p.map(|v| v / len)
    } else {
        [0.0; 3]
    };
    dir[1] += 0.35;
    let dlen = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    if dlen == 0.0 {
        return [0; 3];
    }
    let speed = (f32::from(force) / 6.0).min(18.0);
    dir.map(|v| (v / dlen * speed * 1_000.0).round() as i32)
}

impl Group {
    fn hit_player(&mut self, id: u64, at: Pos) -> Option<Hit> {
        let seen = self.players.entry(id).or_default();
        self.state
            .expose(seen, at)
            .filter(|h| h.damage > 0 || h.force > 0)
    }

    fn hit_actor(&mut self, id: u64, at: Pos) -> Option<Hit> {
        let seen = self.actors.entry(id).or_default();
        self.state
            .expose(seen, at)
            .filter(|h| h.damage > 0 || h.force > 0)
    }
}

impl AuthorityState {
    /// 推进之后按玩家和敌怪所在格子的波强度结算一次伤害与击退。
    pub(super) fn settle_blast(&mut self) -> Result<()> {
        let mut hurt = Vec::new();
        for (player, feet) in self.online_feet() {
            if self.route.dims.current(player).dim != self.route.cur_dim {
                continue;
            }
            let body = [feet[0], feet[1] + 0.9, feet[2]].map(|v| v.floor() as Coord);
            let mut combined: Option<(u16, Hit)> = None;
            for hit in self
                .wildlife
                .blast
                .groups
                .values_mut()
                .filter_map(|g| g.hit_player(player.0, body))
            {
                combined = Some(match combined {
                    None => (hit.force, hit),
                    Some((top, sum)) => (
                        top.max(hit.force),
                        Hit {
                            force: sum.force.saturating_add(hit.force),
                            damage: sum.damage + hit.damage,
                            push: if hit.force > top { hit.push } else { sum.push },
                        },
                    ),
                });
            }
            if let Some((_, hit)) = combined {
                if (hit.damage > 0 || hit.force > 0)
                    && self.life.vitals.rec(player.0).is_some_and(|r| !r.is_dead())
                {
                    hurt.push((player, feet, hit));
                }
            }
        }
        for (player, feet, hit) in hurt {
            let raw_kb = blast_player_kb(hit.push, hit.force);
            let knockback_mm_s = self.players.state.core(player.0).map_or(raw_kb, |core| {
                core.active()
                    .armor_stats(self.players.registry())
                    .reduce_knockback_mm_s(raw_kb)
            });
            let from_mm = (hit.push != [0; 3]).then(|| {
                let feet_mm = feet.map(|v| (v * 1_000.0).round() as Coord);
                [
                    feet_mm[0].saturating_sub(coord(hit.push[0].saturating_mul(1_000))),
                    feet_mm[1].saturating_sub(coord(hit.push[1].saturating_mul(1_000))),
                    feet_mm[2].saturating_sub(coord(hit.push[2].saturating_mul(1_000))),
                ]
            });
            if hit.damage == 0 {
                let creative = self
                    .players
                    .state
                    .core(player.0)
                    .is_some_and(|core| core.mode == Mode::Creative);
                if !creative && knockback_mm_s != [0; 3] {
                    self.life.vitals.record_hurt(
                        player.0,
                        DamageSource::Explosion,
                        0,
                        knockback_mm_s,
                        from_mm,
                    );
                    let now_ms = self.world.now_ms();
                    self.presence
                        .grant_knockback(player, now_ms, knockback_mm_s);
                }
                continue;
            }
            let impact = HurtImpact {
                knockback_mm_s,
                from_mm,
            };
            if let Err(e) =
                self.hurt_with_impact(player, hit.damage, DamageSource::Explosion, impact)
            {
                // 例如死亡处的区块未加载：这一下办不成，不拖垮整个模拟刻。
                eprintln!("mw-network: 玩家 {} 的爆炸伤害没有结算：{e:#}", player.0);
            }
        }
        let Wildlife { actors, blast, .. } = &mut self.wildlife;
        let mut struck = Vec::new();
        for rec in actors.book().active() {
            let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
            let mut combined: Option<(u16, Hit)> = None;
            for hit in blast
                .groups
                .values_mut()
                .filter_map(|g| g.hit_actor(rec.id, at))
            {
                combined = Some(match combined {
                    None => (hit.force, hit),
                    Some((top, sum)) => (
                        top.max(hit.force),
                        Hit {
                            force: sum.force.saturating_add(hit.force),
                            damage: sum.damage + hit.damage,
                            push: if hit.force > top { hit.push } else { sum.push },
                        },
                    ),
                });
            }
            if let Some((_, hit)) = combined {
                struck.push((rec.id, hit.damage, hit.push, hit.force));
            }
        }
        blast.groups.retain(|_, group| {
            group.state.close_round();
            !group.state.is_idle()
        });
        self.blast_mobs(&struck)
    }
}
