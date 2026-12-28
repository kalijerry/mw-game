//! 从实体快照推炽隙守卫在做什么：在挪就是走，停在观察者跟前就是挥砍，
//! 刚挨过打又从快照里消失就在原地播倒下。

use super::{SentinelAction, SentinelDraw, SentinelPose};

/// 这一帧看到的一只。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SentinelSight {
    /// 实体编号。
    pub id: u64,
    /// 脚底的世界坐标。
    pub feet: [f64; 3],
    /// 朝向，弧度。
    pub yaw: f32,
    /// 挨打变红的强度，0..=1。
    pub hurt: f32,
    /// 方块光与天光。
    pub light: [u8; 2],
}

/// 观察者在这么近以内就挥砍；比服务端出手距离略宽。
const REACH: f64 = 3.2;
/// 超过这个速度（格每秒）算在走。
const WALKING: f64 = 0.4;
/// 每走一格迈多少弧度。
const STRIDE_PER_BLOCK: f32 = 3.2;
/// 挨打后多久内消失算被打倒。
const KILL_WINDOW: f32 = 1.5;
/// 倒下画多久。
const DEATH: f32 = 2.5;

struct Tracked {
    sight: SentinelSight,
    speed: f64,
    action: SentinelAction,
    since: f32,
    stride: f32,
    last_hit: f32,
    seen: bool,
}

impl Tracked {
    fn turn_to(&mut self, next: SentinelAction) {
        if next != self.action {
            self.action = next;
            self.since = 0.;
        }
    }
}

/// 记着每只上一帧在哪、正在做什么。
#[derive(Default)]
pub struct SentinelTracker {
    live: Vec<Tracked>,
}

impl SentinelTracker {
    /// 过了 `dt` 秒，看到了 `sights`；返回要画的，包括正在倒下的。
    pub fn update(
        &mut self,
        dt: f32,
        sights: &[SentinelSight],
        viewer: [f64; 3],
        tiles: [u16; 6],
    ) -> Vec<SentinelDraw> {
        let dt = dt.clamp(0., 0.25);
        for t in &mut self.live {
            t.seen = false;
            t.since += dt;
            t.last_hit += dt;
        }
        for &sight in sights {
            let Some(t) = self.live.iter_mut().find(|t| t.sight.id == sight.id) else {
                self.live.push(Tracked {
                    sight,
                    speed: 0.,
                    action: SentinelAction::Idle,
                    since: 0.,
                    stride: 0.,
                    last_hit: f32::MAX,
                    seen: true,
                });
                continue;
            };
            let flat = |i: usize| sight.feet[i] - t.sight.feet[i];
            let step = flat(0).hypot(flat(2));
            // 一帧挪出几格是传送，不算速度也不迈步。
            if step > 4. {
                t.speed = 0.;
            } else if dt > 0. {
                let k = f64::from(1. - (-dt / 0.15).exp());
                t.speed += (step / f64::from(dt) - t.speed) * k;
                t.stride += step as f32 * STRIDE_PER_BLOCK;
            }
            if sight.hurt > t.sight.hurt + 0.2 {
                t.last_hit = 0.;
            }
            t.sight = sight;
            t.seen = true;
            if t.action != SentinelAction::Die {
                let d: f64 = (0..3).map(|i| (viewer[i] - sight.feet[i]).powi(2)).sum();
                t.turn_to(if d < REACH * REACH {
                    SentinelAction::Attack
                } else if t.speed > WALKING {
                    SentinelAction::Walk
                } else {
                    SentinelAction::Idle
                });
            }
        }
        for t in &mut self.live {
            if !t.seen && t.action != SentinelAction::Die && t.last_hit < KILL_WINDOW {
                t.sight.hurt = 0.;
                t.turn_to(SentinelAction::Die);
            }
        }
        self.live
            .retain(|t| t.seen || (t.action == SentinelAction::Die && t.since < DEATH));
        self.live
            .iter()
            .map(|t| SentinelDraw {
                feet: t.sight.feet,
                yaw: t.sight.yaw,
                pose: SentinelPose {
                    action: t.action,
                    time: t.since,
                },
                stride: t.stride,
                hurt: t.sight.hurt,
                tiles,
                light: t.sight.light,
            })
            .collect()
    }
}
