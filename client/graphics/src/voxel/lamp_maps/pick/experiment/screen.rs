//! 从主视图的一组屏幕格估计未遮挡的灯光贡献，并在近似受光点复用样本。
use super::super::tint;
use super::{Candidate, Random};
use crate::voxel::lamp_maps::MORE;
use glam::{Mat4, Vec2, Vec3};
use mw_scene::voxel::lamps::Lamp;

const WIDTH: usize = 6;
const HEIGHT: usize = 4;
const TILES: usize = WIDTH * HEIGHT;

#[derive(Clone, Copy)]
pub(super) struct Camera {
    pub eye: Vec3,
    pub projection: Mat4,
}

impl Camera {
    /// 不把末位误差和不到十六分之一格的抖动当成镜头在移动。
    pub fn moved_since(self, previous: Self) -> bool {
        self.eye.distance_squared(previous.eye) >= 0.0625f32.powi(2)
            || !self.projection.abs_diff_eq(previous.projection, 0.001)
    }

    pub fn forward(self) -> Vec3 {
        Vec3::new(
            self.projection.x_axis.w,
            self.projection.y_axis.w,
            self.projection.z_axis.w,
        )
    }

    fn tile(self, point: Vec3) -> Option<usize> {
        let clip = self.projection * (point - self.eye).extend(1.);
        if clip.w <= 0. || clip.z < 0. || clip.z > clip.w {
            return None;
        }
        let uv = clip.truncate().truncate() / clip.w * 0.5 + Vec2::splat(0.5);
        if uv.min_element() < 0. || uv.max_element() >= 1. || !uv.is_finite() {
            return None;
        }
        Some((uv.x * WIDTH as f32) as usize + WIDTH * (uv.y * HEIGHT as f32) as usize)
    }

    fn rays(self) -> [Vec3; TILES] {
        let inverse = self.projection.inverse();
        std::array::from_fn(|tile| {
            let x = 2. * (tile % WIDTH) as f32 / WIDTH as f32 - 1. + 1. / WIDTH as f32;
            let y = 2. * (tile / WIDTH) as f32 / HEIGHT as f32 - 1. + 1. / HEIGHT as f32;
            inverse
                .project_point3(Vec3::new(x, y, 0.5))
                .normalize_or_zero()
        })
    }
}

struct Light {
    center: Vec3,
    axis: Vec3,
    radius: f32,
    luma: f32,
}

impl Light {
    fn new(candidate: &Candidate, eye: Vec3) -> Self {
        let lamp = &candidate.lamp;
        Self {
            center: Vec3::from(lamp.at) - eye,
            axis: Vec3::from(lamp.side.map(f32::from)),
            radius: f32::from(lamp.level) + 1.,
            luma: tint(lamp).dot(Vec3::new(0.2126, 0.7152, 0.0722)) * candidate.part,
        }
    }

    fn sample(&self, ray: Vec3) -> (f32, Vec3) {
        let mut depth = self.center.dot(ray).max(0.1);
        // 贴墙的灯把样点限制在它出光的一侧。
        let step = ray.dot(self.axis);
        let plane = self.center.dot(self.axis) - 0.05;
        if depth * step < plane {
            if step.abs() < 0.0001 || plane / step < 0.1 {
                return (0., Vec3::ZERO);
            }
            depth = plane / step;
        }
        let point = ray * depth;
        let distance_sq = point.distance_squared(self.center);
        // 给光照范围的边缘一个连续权重；用现有灯光的距离衰减。
        let range = (1. - distance_sq / (self.radius * self.radius)).max(0.);
        (self.luma * range / (1. + 0.6 * distance_sq), point)
    }
}

#[derive(Clone, Copy, Default)]
struct Reservoir {
    selected: Option<usize>,
    mass: f32,
}

impl Reservoir {
    fn offer(&mut self, index: usize, weight: f32, rng: &mut Random) {
        if weight <= 0. {
            return;
        }
        self.mass += weight;
        if rng.unit() * self.mass < weight {
            self.selected = Some(index);
        }
    }
}

#[derive(Clone, Copy)]
struct History {
    lamp: Lamp,
    anchor: Vec3,
    mass: f32,
    weight: f32,
}

#[derive(Default)]
pub(super) struct Screen {
    previous: Option<Camera>,
    history: [Option<History>; TILES],
}

impl Screen {
    pub fn scores(
        &mut self,
        camera: Camera,
        candidates: &[Candidate],
        rng: &mut Random,
    ) -> [f32; MORE] {
        let rays = camera.rays();
        let mut local = [Reservoir::default(); TILES];
        let mut weights = [[0.; MORE]; TILES];
        let mut anchors = [Vec3::ZERO; TILES];
        let focal_x = camera.projection.row(0).truncate().length();
        let focal_y = camera.projection.row(1).truncate().length();
        let mut scores = [0.; MORE];
        for (i, candidate) in candidates.iter().enumerate() {
            let light = Light::new(candidate, camera.eye);
            let center = camera.tile(candidate.lamp.at.into());
            for (tile, &ray) in rays.iter().enumerate() {
                let mut sample = light.sample(ray);
                // 小灯的中心可能落在格间，给它在所属屏幕格留下机会。
                if center == Some(tile) {
                    let (weight, point) = light.sample(light.center.normalize_or_zero());
                    let depth = light.center.dot(camera.forward()).max(0.1);
                    let angle = light.radius.min(2.5) / depth;
                    let coverage = (angle * focal_x * WIDTH as f32).min(1.)
                        * (angle * focal_y * HEIGHT as f32).min(1.);
                    if weight * coverage > sample.0 {
                        sample = (weight * coverage, point);
                    }
                }
                let (weight, point) = sample;
                weights[tile][i] = weight;
                scores[i] += weight;
                local[tile].offer(i, weight, rng);
                if local[tile].selected == Some(i) {
                    anchors[tile] = point;
                }
            }
        }

        let mut combined = local;
        if self.previous.is_some_and(|previous| {
            previous.eye.distance_squared(camera.eye) <= 64.
                && previous.forward().dot(camera.forward()) >= 0.65
        }) {
            for prior in self.history.iter().flatten() {
                if let Some(tile) = camera.tile(prior.anchor) {
                    if let Some(i) = candidates.iter().position(|c| c.lamp == prior.lamp) {
                        let mass = prior.mass * weights[tile][i] / prior.weight;
                        combined[tile].offer(i, 0.5 * mass, rng);
                    }
                }
            }
        }

        for (tile, reservoir) in combined.iter_mut().enumerate() {
            for other in neighbors(tile).into_iter().flatten() {
                if let Some(i) = local[other].selected {
                    let mass = local[other].mass * weights[tile][i] / weights[other][i];
                    reservoir.offer(i, 0.25 * mass, rng);
                }
            }
            if let Some(i) = reservoir.selected {
                // 连续的贡献总量是底分，跨帧和邻域选出的样本加权选图。
                scores[i] += 0.4 * weights[tile][i];
            }
        }

        // 只带本轮本地提案到下一轮，避免同一提案随邻域和历史反复累加。
        self.history = std::array::from_fn(|tile| {
            let i = local[tile].selected?;
            Some(History {
                lamp: candidates[i].lamp,
                anchor: camera.eye + anchors[tile],
                mass: local[tile].mass,
                weight: weights[tile][i],
            })
        });
        self.previous = Some(camera);
        scores
    }
}

fn neighbors(tile: usize) -> [Option<usize>; 4] {
    let (x, y) = (tile % WIDTH, tile / WIDTH);
    [
        (x > 0).then(|| tile - 1),
        (x + 1 < WIDTH).then(|| tile + 1),
        (y > 0).then(|| tile - WIDTH),
        (y + 1 < HEIGHT).then(|| tile + WIDTH),
    ]
}
