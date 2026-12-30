//! 按实际挪了多远迈步，加上跳、游、飞、蹲、爬梯、匍匐和手上动作。只管画面，不影响判定。

mod gesture;
mod hands;
mod moves;

pub use gesture::{Gesture, GestureLayer};

use super::Person;
use glam::{DVec3, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

/// 每走一格摆过的相位，弧度。
const STRIDE: f32 = 2.4;
/// 步行与奔跑的速度，格每秒。
const WALK: f32 = 4.3;
const RUN: f32 = 6.5;
/// 一帧挪得比这还远就是瞬移。
const JUMP: f32 = 4.;
/// 身子最多落后视线多少，弧度。
const NECK: f32 = 0.8;

/// 关节角，弧度。肢体下垂时，正角向身前摆。每对先左后右。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// 身子朝向。
    pub yaw: f32,
    /// 头相对身子的左右扭角与俯仰。
    pub head: [f32; 2],
    /// 上身前倾（负值向前）。
    pub lean: f32,
    /// 整个人绕胯前俯，游泳和快飞时趴平。
    pub prone: f32,
    /// 胯部下沉，格。
    pub drop: f32,
    pub hip: [f32; 2],
    pub knee: [f32; 2],
    pub shoulder: [f32; 2],
    /// 手臂向外张开。
    pub spread: [f32; 2],
    pub elbow: [f32; 2],
}

#[derive(Clone, Copy, Default)]
struct State {
    feet: DVec3,
    yaw: f32,
    speed: f32,
    rise: f32,
    phase: f32,
    air: f32,
    water: f32,
    fly: f32,
    sneak: f32,
    act: f32,
    crawl: f32,
    climb: f32,
    rung: f32,
    draw: f32,
    eat: f32,
}

/// 记着每个人上一帧在哪、步子迈到哪。
#[derive(Default)]
pub struct Walkers {
    states: BTreeMap<u64, State>,
    seconds: f32,
}

fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

fn ease(now: &mut f32, to: f32, dt: f32, tau: f32) {
    *now += (to - *now) * (1. - (-dt / tau).exp());
}

fn on(flag: bool) -> f32 {
    f32::from(u8::from(flag))
}

impl Walkers {
    /// 清除其他人物的动画历史，保留指定人物的状态。
    pub fn retain_player(&mut self, id: u64) {
        self.states.retain(|player, _| *player == id);
    }

    /// 过了 `dt` 秒后各人的姿势，顺序与 `people` 相同。不在名单里的随即忘掉。
    pub fn update(&mut self, dt: f32, people: &[Person]) -> Vec<Pose> {
        self.update_with_gesture(dt, people, None)
    }

    /// 只给选中的角色叠加手势，持物和实际用手动作最后求解。名单里找不到角色时清空手势。
    pub fn update_with_gesture(
        &mut self,
        dt: f32,
        people: &[Person],
        mut gesture: Option<(u64, &mut GestureLayer)>,
    ) -> Vec<Pose> {
        let dt = dt.clamp(0., 0.25);
        self.seconds += dt;
        let mut next = BTreeMap::new();
        let out = people
            .iter()
            .map(|p| {
                let mut s = self.states.get(&p.id).copied().unwrap_or(State {
                    feet: p.feet,
                    yaw: p.yaw,
                    ..State::default()
                });
                s.step(p, dt);
                next.insert(p.id, s);
                let t = self.seconds + (p.id % 97) as f32 * 0.71;
                let mut q = s.body(p, t);
                if let Some((_, layer)) = gesture.take_if(|(id, _)| *id == p.id) {
                    // 弓已抬起时双手完全归拉弓动作，取消手势的余速也不留到松弦后。
                    if s.bow_raise() >= 1. {
                        layer.clear();
                    } else {
                        layer.apply(p, &mut q, dt);
                    }
                }
                s.hands(&mut q, t, p.held.is_some());
                q.head[1] -= q.lean + q.prone;
                q
            })
            .collect();
        if let Some((_, layer)) = gesture {
            layer.clear();
        }
        self.states = next;
        out
    }
}

impl State {
    fn step(&mut self, p: &Person, dt: f32) {
        // 在脚下地面的坐标里量水平和竖直，环上也能走。
        let moved = p.turn.inverse() * (p.feet - self.feet).as_vec3();
        let moved = if moved.length() > JUMP {
            Vec3::ZERO
        } else {
            moved
        };
        let flat = match p.pace {
            Some(pace) => pace * dt,
            None => moved.x.hypot(moved.z),
        };
        if dt > 0. {
            ease(&mut self.speed, flat / dt, dt, 0.1);
            ease(&mut self.rise, moved.y / dt, dt, 0.06);
        }
        self.phase = (self.phase + flat * STRIDE).rem_euclid(TAU);
        self.rung = (self.rung + moved.y * STRIDE * 1.5).rem_euclid(TAU);
        self.feet = p.feet;
        let grounded = p.grounded.unwrap_or(self.rise.abs() < 2.);
        ease(
            &mut self.air,
            on(!grounded && !p.flying && !p.swimming && !p.climbing),
            dt,
            0.08,
        );
        ease(&mut self.water, on(p.swimming && !p.flying), dt, 0.18);
        ease(&mut self.fly, on(p.flying), dt, 0.18);
        ease(&mut self.sneak, on(p.crouching && grounded), dt, 0.07);
        ease(&mut self.act, on(p.acting), dt, 0.06);
        ease(&mut self.crawl, on(p.prone && !p.swimming), dt, 0.1);
        ease(&mut self.climb, on(p.climbing), dt, 0.1);
        ease(&mut self.draw, p.draw.clamp(0., 1.), dt, 0.07);
        ease(&mut self.eat, on(p.eating), dt, 0.1);
        // 走动时身子对着视线；站着时头先转，超过脖子的范围身子才跟。
        let off = turn(self.yaw, p.yaw);
        if self.speed > 0.5 || p.acting || p.draw > 0. {
            self.yaw += off * (1. - (-dt / 0.09).exp());
        } else if off.abs() > NECK {
            self.yaw += off - off.signum() * NECK;
        }
    }

    fn body(&self, p: &Person, t: f32) -> Pose {
        let walk = (self.speed / WALK).min(1.);
        let run = ((self.speed - WALK) / (RUN - WALK)).clamp(0., 1.);
        let (s, c) = self.phase.sin_cos();
        let ground = (1. - self.air)
            * (1. - self.water)
            * (1. - self.fly)
            * (1. - self.climb)
            * (1. - self.crawl);
        let stride = (0.6 + 0.4 * run) * walk * ground;
        let breath = (t * 1.7).sin() * 0.03 * (1. - walk);
        let mut q = Pose {
            yaw: self.yaw,
            head: [
                turn(self.yaw, p.yaw).clamp(-1.2, 1.2),
                p.pitch.clamp(-1.3, 1.3),
            ],
            lean: -(0.05 * walk + 0.2 * run) * ground,
            drop: -(c * c - 0.5) * 0.05 * walk * ground,
            hip: [s * stride, -s * stride],
            // 迈过去的那条腿膝盖向后收。
            knee: [
                -(c.max(0.) * (0.8 + 0.8 * run) + 0.05) * walk * ground,
                -((-c).max(0.) * (0.8 + 0.8 * run) + 0.05) * walk * ground,
            ],
            shoulder: [-s * stride * 0.85, s * stride * 0.85],
            spread: [0.07 + breath, 0.07 + breath],
            elbow: [0.18 + 0.9 * run * ground, 0.18 + 0.9 * run * ground],
            ..Pose::default()
        };
        // 跳起和下落：一腿收、一腿垂，两臂张开保持平衡。
        let a = self.air;
        let up = (self.rise / 5.).clamp(-1., 1.);
        q.hip[0] += a * (0.55 + 0.2 * up);
        q.knee[0] -= a * (0.9 + 0.3 * up);
        q.hip[1] -= a * 0.15;
        q.knee[1] -= a * 0.35;
        for i in 0..2 {
            q.shoulder[i] += a * 0.25;
            q.spread[i] += a * (0.45 - 0.25 * up);
            q.elbow[i] += a * 0.35;
        }
        self.sneaking(&mut q);
        self.swimming(&mut q, t, p.prone);
        self.flying(&mut q, t);
        self.climbing(&mut q);
        self.crawling(&mut q);
        if p.seated {
            (q.hip, q.knee) = ([1.45, 1.45], [-1.35, -1.35]);
            (q.shoulder, q.elbow) = ([0.55, 0.55], [0.75, 0.75]);
            (q.lean, q.drop) = (0., 0.28);
        }
        q
    }
}

#[cfg(test)]
mod tests;
