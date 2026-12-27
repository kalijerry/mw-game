//! 找吃的：顺手打眼前的动物，采眼前的浆果。不为吃的专门长途跑。

use crate::bot::Bot;
use glam::{DVec3, Vec3};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

/// 手里的吃食少于这个数才去弄。
const STOCK: u32 = 4;
/// 离多近的动物和灌木算顺手，格。
const NEAR: f32 = 20.0;
/// 打不过、或会追着人咬的，不惹。
const FIERCE: [&str; 6] = ["bear", "wolf", "tiger", "lion", "boar", "croc"];

impl Bot {
    /// 吃食不够时顺手弄一点。要手里有剑、血还够才去打猎。
    pub(crate) fn forage(&mut self) {
        let food = self.have("raw_meat") + self.have("roast_meat") + self.have("berry");
        if food >= STOCK || self.in_fight {
            return;
        }
        if self.armed() && self.health >= 12 {
            self.hunt_game();
        }
        if self.best_food().is_none() {
            self.pick_berries();
        }
    }

    fn game_near(&self, within: f32) -> Option<(Vec3, f32)> {
        let me = self.feet();
        let eye = self.eye();
        self.game
            .actor_instances(1.0)
            .into_iter()
            .filter(|a| {
                let k = &a.kind_name;
                (k.contains("fauna_") || k.contains("animal_"))
                    && !FIERCE.iter().any(|f| k.contains(f))
            })
            .map(|a| (DVec3::from(a.pos).as_vec3(), a.height))
            .filter(|(p, h)| {
                let to = *p + Vec3::Y * h * 0.6 - eye;
                p.distance(me) < within
                    && (self.sense.all
                        || self
                            .game
                            .pick_far(eye, to.normalize_or_zero(), to.length())
                            .is_none())
            })
            .min_by(|a, b| a.0.distance(me).total_cmp(&b.0.distance(me)))
    }

    /// 追上最近的一只打倒，捡肉。最多追十秒。
    fn hunt_game(&mut self) {
        let Some(mut last) = self.game_near(NEAR) else {
            return;
        };
        let had = self.have("raw_meat");
        let deaths = self.diary.all.deaths;
        self.take_best_weapon();
        for _ in 0..200 {
            let Some(at) = self.game_near(NEAR) else {
                break;
            };
            if self.diary.all.deaths > deaths || self.threat(8.0).is_some() {
                return;
            }
            last = at;
            let mid = at.0 + Vec3::Y * at.1 * 0.6;
            let far = (mid - self.eye()).length();
            let (mouse_delta, _) = self.turn_to(mid);
            let mut input = FrameInput {
                mouse_delta,
                attack_held: far < 4.0,
                ..FrameInput::default()
            };
            input.movement.forward = if far > 2.5 { 1.0 } else { 0.0 };
            input.movement.jump = far > 3.0;
            input.movement.sneak = self.by_cliff();
            self.tick(input);
        }
        // 走到倒下的地方，肉才吸得进来。
        let spot = last.0;
        let _ = self.go(spot, &move |_, p| crate::path::mid(p).distance(spot) < 2.0);
        self.pick_up("raw_meat", had);
    }

    fn pick_berries(&mut self) {
        let Some(shrub) = self.game.registry().lookup("base:shrub") else {
            return;
        };
        let me = self.feet();
        let near = self.sense.known(&self.game, shrub, me, 1);
        let close = |p: &BlockPos| crate::path::mid(*p).distance(me) < NEAR;
        if near.first().is_some_and(close) {
            let _ = self.get("berry", 1);
        }
    }
}
