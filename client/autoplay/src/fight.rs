//! 遇敌：看得见的打掉，打不过就跑；死了记下遗物箱再重生。

use crate::bot::{Bot, DT};
use crate::diary::Doing;
use glam::{DVec3, Vec3};
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

/// 打了十五秒还没分出胜负，多半够不着，先不理它这么久，秒。
const TRUCE: f64 = 45.0;

/// 一只敌对生物。
#[derive(Clone, Debug)]
pub struct Foe {
    /// 种类名。
    pub kind_name: String,
    /// 脚的位置。
    pub pos: [f32; 3],
    /// 身高。
    pub height: f32,
}

/// `within` 格内最近的敌对生物。
fn nearest_foe(game: &VoxelGame, from: Vec3, within: f32, seen_from: Option<Vec3>) -> Option<Foe> {
    let seen = |pos: [f32; 3], height: f32| {
        let Some(eye) = seen_from else { return true };
        let to = Vec3::from(pos) + Vec3::Y * height * 0.6 - eye;
        game.pick_far(eye, to.normalize_or_zero(), to.length())
            .is_none()
    };
    game.actor_instances(1.0)
        .into_iter()
        .filter(|a| a.kind_name.contains("mob_"))
        .map(|a| ((DVec3::from(a.pos) - from.as_dvec3()).length() as f32, a))
        .filter(|(d, a)| *d < within && seen(a.pos.map(|v| v as f32), a.height))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, a)| Foe {
            kind_name: a.kind_name,
            pos: a.pos.map(|v| v as f32),
            height: a.height,
        })
}

impl Bot {
    /// 记下死因和遗物箱的位置。
    pub(crate) fn bury(&mut self, out: &FrameOutput) {
        // 死讯由服务端另发；帧里带的也认。
        let told = self.link.net.died.take();
        let framed = out.died.as_ref().map(|d| (d.source, d.relic));
        if let Some((source, relic)) = framed.or(told) {
            self.diary.note(format!("死因：{source:?}"));
            if source == mw_play::DamageSource::Lava {
                self.lava_deaths = self.lava_deaths.saturating_add(1);
            } else {
                self.lava_deaths = 0;
            }
            if self.lava_deaths >= 2 {
                self.diary
                    .note(format!("连续死于岩浆 {} 次，放弃遗物箱", self.lava_deaths));
                self.graves.clear();
            } else if let Some(at) = relic {
                let dim = self.game.active_dimension_slug().to_owned();
                self.graves.push((dim, at, 0));
            }
        }
    }

    /// 死了：等遗物箱放好，再重生。
    pub(crate) fn die(&mut self) {
        self.diary.all.deaths += 1;
        let at = self.cell();
        self.diary.note(format!("死在 {},{},{}", at.x, at.y, at.z));
        // 遗物箱在倒下后的下一帧才放好。
        for _ in 0..20 {
            let out = self.raw_frame(&FrameInput::default(), DT);
            self.bury(&out);
        }
        self.revive();
        self.health = 0;
    }

    /// 离得最近的敌对生物。
    pub fn threat(&self, within: f32) -> Option<Foe> {
        nearest_foe(&self.game, self.feet(), within, None)
    }

    /// 看得见的敌对生物里最近的。
    pub(crate) fn foe_in_sight(&self, within: f32) -> Option<Foe> {
        nearest_foe(&self.game, self.feet(), within, Some(self.eye()))
    }

    /// 赤手空拳或者血不多了，打不过。
    fn weak(&self) -> bool {
        should_flee(self.health, self.armed())
    }

    /// 背着怪跑开。敌怪比人慢，跑直线就能甩掉。
    fn flee(&mut self) {
        self.truce = flee_truce_until(self.diary.all.total(), self.truce);
        let was = std::mem::replace(&mut self.diary.doing, Doing::Fight);
        let deaths = self.diary.all.deaths;
        let mut anchor = self.feet();
        for i in 0..200 {
            let Some(a) = self.threat(14.0) else { break };
            if self.diary.all.deaths > deaths {
                break;
            }
            if i > 0 && i % 40 == 0 {
                let moved = (self.feet() - anchor).with_y(0.0).length();
                if moved < 0.35 {
                    break;
                }
                anchor = self.feet();
            }
            let away = (self.feet() - Vec3::from(a.pos))
                .with_y(0.0)
                .normalize_or(Vec3::X);
            // 前面有坎就跳，跑不动就偏个方向。
            let side = Vec3::new(-away.z, 0.0, away.x) * (i / 40 % 3 - 1) as f32 * 0.7;
            let look = self.eye() + (away + side) * 5.0;
            let mut input = FrameInput {
                mouse_delta: self.turn_to(look).0,
                ..FrameInput::default()
            };
            input.movement.forward = 1.0;
            input.movement.sprint = self.game.hunger_view().bar > 6;
            input.movement.jump = true;
            self.tick(input);
        }
        self.truce = flee_truce_until(self.diary.all.total(), self.truce);
        self.diary.doing = was;
    }

    /// 看得见的怪先打掉，最多打十五秒。
    pub(crate) fn fight(&mut self) {
        self.in_fight = true;
        if self.weak() {
            self.flee();
            self.in_fight = false;
            return;
        }
        let was = std::mem::replace(&mut self.diary.doing, Doing::Fight);
        let deaths = self.diary.all.deaths;
        self.take_best_weapon();
        let mut hidden = 0;
        for round in 0..300 {
            if round == 299 {
                self.truce = flee_truce_until(self.diary.all.total(), self.truce);
            }
            let Some(a) = self.foe_in_sight(11.0) else {
                // 躲到拐角后面了，等两下看它出不出来。
                hidden += 1;
                if hidden > 10 {
                    break;
                }
                self.tick(FrameInput::default());
                continue;
            };
            if self.diary.all.deaths > deaths {
                break;
            }
            if self.weak() {
                self.truce = flee_truce_until(self.diary.all.total(), self.truce);
                break;
            }
            let mid = Vec3::from(a.pos) + Vec3::Y * a.height * 0.6;
            let (mouse_delta, _) = self.turn_to(mid);
            let far = (mid - self.eye()).length();
            let mut input = FrameInput {
                mouse_delta,
                attack_held: far < 4.0,
                ..FrameInput::default()
            };
            input.movement.forward = if far > 2.5 { 1.0 } else { -0.3 };
            input.movement.jump = far > 2.5;
            self.tick(input);
        }
        self.diary.doing = was;
        self.in_fight = false;
    }

    /// 没吃的就顺手采眼前的浆果。有的地方走多远也没有灌木，专门出去找会把时限耗光。
    pub(crate) fn forage(&mut self) {
        let Some(shrub) = self.game.registry().lookup("base:shrub") else {
            return;
        };
        let me = self.feet();
        let near = self.sense.known(&self.game, shrub, me, 1);
        // 二十四格以内才算顺手。
        let close = |p: &BlockPos| crate::path::mid(*p).distance(me) < 24.0;
        if self.best_food().is_none() && near.first().is_some_and(close) {
            let _ = self.get("berry", 1);
        }
    }

    /// 背包里饱腹度最高的食物：`(key, satiety, eat_ms)`。
    pub(crate) fn best_food(&self) -> Option<(String, u32, u32)> {
        self.inv
            .inv
            .slots()
            .iter()
            .flatten()
            .filter_map(|s| {
                let d = self.items.get(s.item);
                let f = d.food.as_ref().filter(|f| f.satiety > 0)?;
                Some((d.key.clone(), f.satiety, f.eat_duration_ms()))
            })
            .max_by_key(|(_, sat, _)| *sat)
    }

    /// 饥饿或低血且背包有食物时自动进食。
    pub(crate) fn eat_if_needed(&mut self) -> bool {
        let now = self.diary.all.total();
        if now < self.eat_cooldown {
            return false;
        }
        let h = self.game.hunger_view();
        let low =
            h.max > 0 && (h.bar <= 14 || (self.health > 0 && self.health < 14 && h.bar < h.max));
        let Some((key, _, eat_ms)) = low.then(|| self.best_food()).flatten() else {
            return false;
        };
        // 先设冷却防止 tick() 重入，若吃掉则保持短冷却避免连吃浪费。
        self.eat_cooldown = now + 15.0;
        let prev = self.inv.selected;
        let before = self.have(&key);
        let deaths = self.diary.all.deaths;
        if self.hold(&key).is_ok() {
            let frames = (eat_ms as f32 / (DT * 1000.0)).ceil() as u32 + 4;
            for _ in 0..frames {
                if self.diary.all.deaths > deaths || self.have(&key) < before {
                    break;
                }
                self.tick(FrameInput {
                    use_held: true,
                    ..FrameInput::default()
                });
            }
            self.await_server();
        }
        let _ = self.hold_slot(prev);
        self.have(&key) < before
    }
}

/// 血量偏低或赤手空拳时应先避战。
fn should_flee(health: u32, armed: bool) -> bool {
    health < 8 || !armed
}

/// 逃跑或超时脱离后至少冷静到 `now + TRUCE`，不缩短已有冷却。
fn flee_truce_until(now: f64, current: f64) -> f64 {
    current.max(now + TRUCE)
}

#[cfg(test)]
mod tests {
    use super::{flee_truce_until, should_flee, TRUCE};

    #[test]
    fn flee_truce_sets_cooldown_and_never_shortens_existing() {
        let first = flee_truce_until(100.0, 0.0);
        assert_eq!(first, 100.0 + TRUCE);
        // 已有更长冷却时不缩短。
        assert_eq!(flee_truce_until(110.0, 200.0), 200.0);
        // 冷却过后重新设置。
        assert_eq!(flee_truce_until(210.0, 200.0), 210.0 + TRUCE);
    }

    #[test]
    fn flee_cooldown_blocks_reentry_until_elapsed() {
        let truce = flee_truce_until(50.0, 0.0);
        assert!(50.0 < truce);
        assert!(50.0 + TRUCE - 0.05 < truce);
        assert!(truce <= 50.0 + TRUCE);
    }

    #[test]
    fn should_flee_matches_low_health_or_unarmed() {
        assert!(should_flee(7, true));
        assert!(should_flee(20, false));
        assert!(should_flee(0, false));
        assert!(!should_flee(8, true));
        assert!(!should_flee(20, true));
    }
}
