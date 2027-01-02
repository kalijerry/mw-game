//! 在辅助骨骼上做二次运动。关键帧确定关节的目标，点弹簧只改变朝向，盒子不拉伸。
//! 不参与人物碰撞。世界位移先用双精度作差，弹簧只保留相对脚底的位置。

mod budget;
pub use budget::{DrapeBudget, DrapeStats};

use super::mesh::{assemble, PoseFrame};
use super::style::UNIT;
use super::wardrobe::{Anchor, Joint, Spring};
use super::{FigureDraw, Outfit, Person};
use crate::voxel::ChunkMesh;
use glam::{Affine3A, DVec3, Quat, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;

/// 按人物标识保存衣物的运动历史。每帧合并处理画面与仅投影的人物。
#[derive(Default)]
pub struct Dresser {
    budget: DrapeBudget,
    states: BTreeMap<u64, Worn>,
}

impl Dresser {
    /// 清除其他人物的动画历史，保留指定人物的状态。
    pub fn retain_player(&mut self, id: u64) {
        self.states.retain(|player, _| *player == id);
    }

    /// 清除指定人物的衣物关节运动历史（用于屏蔽、改选或离场）。
    pub fn clear_player(&mut self, id: u64) {
        self.states.remove(&id);
    }

    /// `figures` 的前 `visible` 人进入画面，其余只进影子和倒影。离场后立即释放。
    pub fn meshes(
        &mut self,
        figures: &[FigureDraw],
        visible: usize,
        revision: u64,
        dt: f32,
    ) -> (Vec<ChunkMesh>, Vec<ChunkMesh>) {
        let (seen, unseen) = figures.split_at(visible);
        let main = assemble(seen, revision, self, dt);
        let shadow = assemble(unseen, revision, self, dt);
        self.states.retain(|_, w| std::mem::take(&mut w.present));
        (main, shadow)
    }

    pub(super) fn pose(
        &mut self,
        item: &Arc<Outfit>,
        p: &Person,
        dt: f32,
        facing: Quat,
        frame: &PoseFrame,
    ) -> &Worn {
        let target = self.budget.strength(p.feet);
        let state = self
            .states
            .entry(p.id)
            .or_insert_with(|| Worn::new(item, target));
        if !Arc::ptr_eq(&state.outfit, item) {
            *state = Worn::new(item, target);
        }
        state.present = true;
        let travel = (p.feet - state.feet).as_vec3();
        state.feet = p.feet;
        // 卡顿或传送后从新目标起步，避免用整段位移施加冲量。
        let continuous = (1e-6..=0.2).contains(&dt) && travel.length_squared() <= 16.;
        if dt.is_finite() && dt > 0. {
            state.clock += f64::from(dt);
        }
        if !continuous && dt != 0. {
            state.weight = target;
        }
        let weight = state.fade(target, dt);
        for (i, joint) in item.joints.iter().enumerate() {
            let parent = state.transform(joint.parent, frame);
            let pivot = joint.pivot * UNIT;
            let at = parent.transform_point3(pivot);
            let mut pose = parent * around(pivot, joint.rotation(state.clock));
            if let Some(spring) = joint.spring.filter(|_| weight > 0.) {
                if state.tails.is_empty() {
                    state.tails = vec![None; item.joints.len()];
                }
                let rest = pose.transform_vector3((spring.tip - joint.pivot) * UNIT);
                let head = facing * at;
                let goal = head + facing * rest;
                let tail = &mut state.tails[i];
                let next = match *tail {
                    Some(last)
                        if dt == 0.
                            && travel == Vec3::ZERO
                            && head == last.head
                            && goal == last.goal =>
                    {
                        last
                    }
                    Some(last) if continuous => last.advance(head, goal, travel, spring, dt),
                    _ => Tail {
                        head,
                        goal,
                        pos: goal,
                        velocity: Vec3::ZERO,
                    },
                };
                *tail = Some(next);
                let to = facing.inverse() * (next.pos - head);
                let swing = Quat::from_rotation_arc(rest.normalize(), to.normalize());
                let rotation = if weight < 1. {
                    Quat::IDENTITY.slerp(swing, weight)
                } else {
                    swing
                };
                pose = around(at, rotation) * pose;
            }
            state.transforms[i] = pose;
        }
        state
    }
}

fn around(pivot: Vec3, q: Quat) -> Affine3A {
    Affine3A::from_rotation_translation(q, pivot - q * pivot)
}

impl Joint {
    fn rotation(&self, seconds: f64) -> Quat {
        let keys = &self.keys;
        let Some(&(period, end)) = keys.last() else {
            return Quat::IDENTITY;
        };
        if keys.len() == 1 {
            return end;
        }
        let time = (seconds % f64::from(period)) as f32;
        let right = keys.partition_point(|&(t, _)| t < time).max(1);
        let (a, start) = keys[right - 1];
        let (b, finish) = keys[right];
        start.slerp(finish, (time - a) / (b - a))
    }
}

pub(super) struct Worn {
    outfit: Arc<Outfit>,
    present: bool,
    clock: f64,
    feet: DVec3,
    weight: f32,
    transforms: Vec<Affine3A>,
    tails: Vec<Option<Tail>>,
}

impl Worn {
    fn new(item: &Arc<Outfit>, weight: f32) -> Self {
        Self {
            outfit: item.clone(),
            present: false,
            clock: 0.,
            feet: DVec3::ZERO,
            transforms: vec![Affine3A::IDENTITY; item.joints.len()],
            weight,
            tails: Vec::new(),
        }
    }

    pub(super) fn transform(&self, anchor: Anchor, frame: &PoseFrame) -> Affine3A {
        match anchor {
            Anchor::Body(bone) => frame.world[bone as usize],
            Anchor::Joint(i) => self.transforms[i],
        }
    }
}

#[derive(Clone, Copy)]
struct Tail {
    head: Vec3,
    goal: Vec3,
    pos: Vec3,
    velocity: Vec3,
}

impl Tail {
    fn advance(self, head: Vec3, goal: Vec3, travel: Vec3, s: Spring, dt: f32) -> Self {
        let steps = (dt * 240.).ceil().max(1.);
        let h = dt / steps;
        let omega = TAU * s.frequency;
        let mut velocity = self.velocity;
        let mut pos = self.pos - travel;
        let rest = goal - head;
        let length = rest.length();
        let axis = rest / length;
        let (sin, cos) = s.limit.sin_cos();
        // 插值运动的锚点，避免低帧率时把整帧的位移当成一个子步。
        for i in 1..=steps as u32 {
            let t = i as f32 / steps;
            let root = (self.head - travel).lerp(head, t);
            let target = (self.goal - travel).lerp(goal, t);
            let dir = (target - root).try_normalize().unwrap_or(axis);
            let accel = omega * omega * (target - pos) - (2. * s.damping * omega) * velocity;
            let trial = pos + (velocity + accel * h) * h;
            // 把自由末端投影回定长球面，并限制在目标朝向的圆锥内。
            let mut ray = (trial - root).try_normalize().unwrap_or(dir);
            let dot = dir.dot(ray);
            if dot < cos {
                let side = dir
                    .cross(ray)
                    .cross(dir)
                    .try_normalize()
                    .unwrap_or_else(|| dir.any_orthonormal_vector());
                ray = dir * cos + side * sin;
            }
            let next = root + length * ray;
            velocity = (next - pos) / h;
            pos = next;
        }
        Self {
            head,
            goal,
            pos,
            velocity,
        }
    }
}
