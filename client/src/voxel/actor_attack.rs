//! 生物敌怪的出手动作：按离本机玩家多远、面朝哪边推断，只改画面。
//!
//! 服务端贴近就打、之后按冷却再打；这里照同样的节拍摆姿势，不参与伤害和判定。
//! 弓手另以身边新冒出的箭对拍。震荡者一到触及圈就自爆，所以蓄力按逼近的距离渐强。

use crate::voxel::actor_anim::ActorAnim;
use crate::voxel::actors::ActorRenderInstance;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;

/// 近战出手的水平距离与冷却，对齐战斗包的触及圈。
const REACH: f32 = 2.1;
const MELEE_SECONDS: f32 = 1.0;
/// 弓手射程与冷却。
const BOW_REACH: f32 = 9.0;
const BOW_SECONDS: f32 = 2.0;
/// 扑出去与松弦各占多久，秒。
const LUNGE_SECONDS: f32 = 0.3;
/// 下一次扑击前收身多久，秒。
const COIL_SECONDS: f32 = 0.35;
/// 震荡者从多远开始蓄力，到多近蓄满。
const CHARGE_FROM: f32 = 5.0;
const CHARGE_FULL: f32 = 2.0;
/// 扑击时画面上往前探多远，格。
const LEAP: f64 = 0.45;
/// 面朝方向与玩家方向差在这以内才算冲着他，弧度。
const FACING: f32 = 0.7;
/// 新箭出现在弓手这么近以内算它射的，格。
const ARROW_NEAR: f64 = 2.5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Melee,
    Bow,
    Charge,
}

fn style(kind: &str) -> Option<Style> {
    match kind {
        "base:mob_wanderer" | "base:mob_crawler" | "base:mob_glider" => Some(Style::Melee),
        "base:mob_wanderer_ranged" => Some(Style::Bow),
        "base:mob_shocker" => Some(Style::Charge),
        _ => None,
    }
}

/// 记着每只敌怪这一轮出手走了多久。
#[derive(Default)]
pub struct Attacks {
    clocks: HashMap<u64, f32>,
    arrows: HashSet<u64>,
}

/// 一轮里第 `t` 秒的（收身或拉弓，扑出或松弦），都在 0..=1。
fn phase(style: Style, t: f32) -> (f32, f32) {
    let lunge = if t < LUNGE_SECONDS {
        (t / LUNGE_SECONDS * PI).sin()
    } else {
        0.0
    };
    let coil = match style {
        Style::Bow => ((t - LUNGE_SECONDS) / 0.8).clamp(0.0, 1.0),
        _ => ((t - (MELEE_SECONDS - COIL_SECONDS)) / COIL_SECONDS).clamp(0.0, 1.0),
    };
    (coil, lunge)
}

impl Attacks {
    /// 过了 `dt` 秒：给 `poses` 填上出手量，返回画面上该用的位置（扑击时往前探）。
    pub fn update<'a>(
        &mut self,
        dt: f32,
        actors: &'a [ActorRenderInstance],
        viewer: [f64; 3],
        poses: &mut [ActorAnim],
    ) -> Cow<'a, [ActorRenderInstance]> {
        let dt = dt.clamp(0.0, 0.25);
        let shots: Vec<[f64; 3]> = actors
            .iter()
            .filter(|a| a.kind_name == "base:shot_arrow" && !self.arrows.contains(&a.id))
            .map(|a| a.pos)
            .collect();
        self.arrows.clear();
        let mut kept = HashMap::new();
        let mut out = Cow::Borrowed(actors);
        for (i, (a, pose)) in actors.iter().zip(poses).enumerate() {
            if a.kind_name == "base:shot_arrow" {
                self.arrows.insert(a.id);
                continue;
            }
            let Some(style) = style(&a.kind_name) else {
                continue;
            };
            let dx = (viewer[0] - a.pos[0]) as f32;
            let dz = (viewer[2] - a.pos[2]) as f32;
            let dist = dx.hypot(dz);
            let level = (-0.5..=3.6).contains(&((viewer[1] - a.pos[1]) as f32));
            let off = dx.atan2(dz) - pose.yaw.unwrap_or(a.yaw);
            let facing = off.sin().atan2(off.cos()).abs() < FACING;
            if style == Style::Charge {
                if level && facing {
                    let near = (CHARGE_FROM - dist) / (CHARGE_FROM - CHARGE_FULL);
                    pose.coil = near.clamp(0.0, 1.0);
                }
                continue;
            }
            let (reach, period) = match style {
                Style::Bow => (BOW_REACH, BOW_SECONDS),
                _ => (REACH, MELEE_SECONDS),
            };
            let aiming = level && facing && dist <= reach;
            let shot = style == Style::Bow
                && shots
                    .iter()
                    .any(|p| (p[0] - a.pos[0]).hypot(p[2] - a.pos[2]) < ARROW_NEAR);
            let next = match self.clocks.get(&a.id) {
                _ if shot => Some(0.0),
                None => aiming.then_some(0.0),
                Some(t) => {
                    let t = t + dt;
                    // 走开了也把手上这一下做完。
                    if aiming {
                        Some(if t >= period { t - period } else { t })
                    } else {
                        (t < LUNGE_SECONDS).then_some(t)
                    }
                }
            };
            let Some(t) = next else {
                continue;
            };
            kept.insert(a.id, t);
            (pose.coil, pose.lunge) = phase(style, t);
            if style == Style::Melee && pose.lunge > 0.0 {
                let yaw = pose.yaw.unwrap_or(a.yaw);
                // 别探进玩家身体里。
                let far = (LEAP * f64::from(pose.lunge)).min(f64::from(dist - 1.2).max(0.0));
                let moved = &mut out.to_mut()[i];
                moved.pos[0] += f64::from(yaw.sin()) * far;
                moved.pos[2] += f64::from(yaw.cos()) * far;
            }
        }
        self.clocks = kept;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mob(kind: &str, z: f64) -> ActorRenderInstance {
        ActorRenderInstance {
            id: 1,
            kind_name: kind.into(),
            pos: [0.0, 0.0, z],
            yaw: 0.0,
            tilt: [0.0; 2],
            half_width: 0.35,
            height: 1.8,
        }
    }

    fn run(at: &mut Attacks, a: &[ActorRenderInstance], dt: f32) -> (ActorAnim, f64) {
        let mut poses = vec![ActorAnim::default(); a.len()];
        let moved = at.update(dt, a, [0.0, 1.6, 0.0], &mut poses);
        (poses[0], moved[0].pos[2])
    }

    #[test]
    fn a_melee_mob_in_reach_lunges_at_once_then_coils_before_the_next() {
        let mut attacks = Attacks::default();
        let a = [mob("base:mob_crawler", -1.8)];
        run(&mut attacks, &a, 0.0);
        let (pose, z) = run(&mut attacks, &a, 0.15);
        assert!(pose.lunge > 0.9 && z > -1.5, "{pose:?} {z}");
        run(&mut attacks, &a, 0.25);
        run(&mut attacks, &a, 0.25);
        let (pose, z) = run(&mut attacks, &a, 0.25);
        assert!(pose.coil > 0.5 && pose.lunge == 0.0 && z == -1.8);
    }

    #[test]
    fn far_or_turned_away_mobs_keep_still() {
        let mut attacks = Attacks::default();
        let far = [mob("base:mob_wanderer", -6.0)];
        assert_eq!(run(&mut attacks, &far, 0.1).0, ActorAnim::default());
        let mut back = mob("base:mob_wanderer", -1.5);
        back.yaw = PI;
        assert_eq!(run(&mut attacks, &[back], 0.1).0, ActorAnim::default());
    }

    #[test]
    fn a_shocker_charges_harder_as_it_closes_in() {
        let mut attacks = Attacks::default();
        let wide = run(&mut attacks, &[mob("base:mob_shocker", -4.0)], 0.1).0;
        let near = run(&mut attacks, &[mob("base:mob_shocker", -2.0)], 0.1).0;
        assert!(wide.coil > 0.0 && wide.coil < 0.5 && near.coil == 1.0);
    }
}
