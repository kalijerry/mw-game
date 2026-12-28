//! 从实体快照推守卫在做什么：线上没有动作字段，只看它怎么挪、挨没挨打、还在不在。
//!
//! 脚下有实地是地面；离地时快速下降是降落、上升是起飞、猛冲是俯冲出招，其余是盘旋。
//! 刚挨过打又从快照里消失，就在原地播倒下。

use super::{WardenAction, WardenDraw, WardenPose};

/// 这一帧看到的一只守卫。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WardenSight {
    /// 实体编号。
    pub id: u64,
    /// 脚底的世界坐标。
    pub feet: [f64; 3],
    /// 朝向，弧度。
    pub yaw: f32,
    /// 脚下有没有实地。
    pub grounded: bool,
    /// 挨打变红的强度，0..=1。
    pub hurt: f32,
    /// 方块光与天光。
    pub light: [u8; 2],
}

/// 升降超过这个速度（格每秒）算起飞或降落。
const CLIMB: f64 = 1.2;
/// 空中超过这个速度是俯冲。
const DIVE: f64 = 10.;
/// 地面上观察者在这么近以内就出招。
const SWIPE_RANGE: f64 = 6.;
/// 换动作时过渡的秒数。
const BLEND: f32 = 0.25;
/// 挨打后多久内消失算被打倒。
const KILL_WINDOW: f32 = 1.5;
/// 倒下画多久。
const DEATH: f32 = 4.;

struct Tracked {
    sight: WardenSight,
    speed: [f64; 3],
    action: WardenAction,
    since: f32,
    old: Option<WardenPose>,
    last_hit: f32,
    seen: bool,
}

/// 起飞和俯冲时身子已经在动，跳过原地蓄势那一段。
fn start_of(action: WardenAction) -> f32 {
    match action {
        WardenAction::Takeoff => 0.45,
        WardenAction::Attack => 0.6,
        _ => 0.,
    }
}

/// 记着每只守卫上一帧在哪、正在做什么。
#[derive(Default)]
pub struct WardenTracker {
    clock: f32,
    live: Vec<Tracked>,
}

/// 这一帧该做什么。起飞落地的收尾动作没播完前接着播。
fn choose(t: &Tracked, viewer: [f64; 3]) -> WardenAction {
    use WardenAction::{Attack, Ground, Hover, Hurt, Land, Swipe, Takeoff};
    let [x, y, z] = t.speed;
    if !t.sight.grounded {
        return if (x * x + y * y + z * z).sqrt() > DIVE {
            Attack
        } else if y < -CLIMB {
            Land
        } else if y > CLIMB || (t.action == Takeoff && t.since < 1.5) {
            Takeoff
        } else {
            Hover
        };
    }
    let near = {
        let d: f64 = (0..3).map(|i| (viewer[i] - t.sight.feet[i]).powi(2)).sum();
        d < SWIPE_RANGE * SWIPE_RANGE
    };
    match t.action {
        Land if t.since < 1.8 => Land,
        Attack | Hover | Takeoff => Land,
        Hurt if t.since < 0.45 => Hurt,
        _ if t.last_hit == 0. => Hurt,
        Swipe if t.since < 1.6 => Swipe,
        _ if near => Swipe,
        _ => Ground,
    }
}

impl Tracked {
    fn turn_to(&mut self, next: WardenAction, shield: bool) {
        if next == self.action {
            return;
        }
        self.old = Some(self.pose(shield));
        self.action = next;
        self.since = start_of(next);
    }

    fn pose(&self, shield: bool) -> WardenPose {
        WardenPose {
            action: self.action,
            time: self.since,
            shield,
        }
    }

    fn draw(&self, clock: f32, shield: bool, tiles: [u16; 6]) -> WardenDraw {
        let k = (self.since - start_of(self.action)) / BLEND;
        WardenDraw {
            feet: self.sight.feet,
            yaw: self.sight.yaw,
            pose: self.pose(shield),
            from: self.old.filter(|_| k < 1.).map(|old| (old, k)),
            clock,
            hurt: self.sight.hurt,
            tiles,
            light: self.sight.light,
        }
    }
}

impl WardenTracker {
    /// 过了 `dt` 秒，看到了 `sights`；返回要画的守卫，包括正在倒下的。
    pub fn update(
        &mut self,
        dt: f32,
        sights: &[WardenSight],
        shield: bool,
        viewer: [f64; 3],
        tiles: [u16; 6],
    ) -> Vec<WardenDraw> {
        let dt = dt.clamp(0., 0.25);
        self.clock += dt;
        for t in &mut self.live {
            t.seen = false;
            t.since += dt;
            t.last_hit += dt;
        }
        for &sight in sights {
            let Some(t) = self.live.iter_mut().find(|t| t.sight.id == sight.id) else {
                let action = if sight.grounded {
                    WardenAction::Ground
                } else {
                    WardenAction::Hover
                };
                self.live.push(Tracked {
                    sight,
                    speed: [0.; 3],
                    action,
                    since: BLEND,
                    old: None,
                    last_hit: f32::MAX,
                    seen: true,
                });
                continue;
            };
            let step: [f64; 3] = std::array::from_fn(|i| sight.feet[i] - t.sight.feet[i]);
            // 一帧挪出几格是传送，不算速度。
            if step.iter().map(|v| v * v).sum::<f64>() > 16. {
                t.speed = [0.; 3];
            } else if dt > 0. {
                let k = f64::from(1. - (-dt / 0.1).exp());
                for (speed, moved) in t.speed.iter_mut().zip(step) {
                    *speed += (moved / f64::from(dt) - *speed) * k;
                }
            }
            if sight.hurt > t.sight.hurt + 0.2 {
                t.last_hit = 0.;
            }
            t.sight = sight;
            t.seen = true;
            if t.action != WardenAction::Die {
                let next = choose(t, viewer);
                t.turn_to(next, shield);
            }
        }
        for t in &mut self.live {
            if !t.seen && t.action != WardenAction::Die && t.last_hit < KILL_WINDOW {
                t.sight.hurt = 0.;
                t.turn_to(WardenAction::Die, shield);
            }
        }
        self.live
            .retain(|t| t.seen || (t.action == WardenAction::Die && t.since < DEATH));
        self.live
            .iter()
            .map(|t| t.draw(self.clock, shield, tiles))
            .collect()
    }
}
