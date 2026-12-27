//! 每帧只给可能影响画面的生物拼网格，其余的不拼。
//!
//! 同一份动态网格除了主画面，还画进近处的太阳阴影图、水面的平面倒影、反光面里追踪的倒影和
//! 监控画面，所以逐个问：这几处有没有一处用得上它。拿不准的一律留下。
use glam::{DMat4, DVec3, Mat4, Vec2, Vec3};
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_scene::voxel::actor_anim::ActorAnim;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::daylight::Daylight;
use mw_scene::voxel::figure::DrapeBudget;
use mw_scene::voxel::monitor::{self, Feed, Monitor};
use mw_scene::voxel::shadow::shadow_matrix;
use mw_scene::voxel::sky::{DayCycle, SkyState};
use mw_scene::voxel::Frustum;
mod hash;

use hash::IdSet;
use std::sync::OnceLock;

/// 反光面里的倒影收多远以内的面，与渲染器 `voxel/movers.rs` 的 `REACH` 一致。
const MIRROR: f32 = 48.;
/// 平面倒影的视野横、竖各放宽多少倍，与渲染器 `voxel/water/turned.rs` 的 `ROOM` 一致。
const ROOM: Vec2 = Vec2::new(1.15, 1.35);
/// 主画面也放宽一些：窗口刚变大的那一帧，渲染器报的还是旧的宽高比。
const SPARE: Vec2 = Vec2::splat(1.15);
/// 近、远裁剪面。最高档画到 4000 格，比 `Frame::far` 远得多，所以这里不按 `Frame::far` 剔除。
const NEAR: f32 = 0.035;
const FAR: f32 = 10_000.;
/// 阴影图不是每帧重画。相机每个轴走出 1 格才重画，斜着最多差 1.8 格；太阳转过 0.004 弧度才重画，
/// 而且贴着地平线的光会被抬高 0.02 弧度，在 3.3 倍半径处合起来差 5.1 格。
const LAG: f32 = 8.;
/// 太阳的高度（方向的 y）在正负这么多以内时，投影子的可能是太阳，也可能是月亮。
const HANDOVER: f32 = 0.1;
/// 造型从脚底伸出去至少按这么远算，格。默认材质包里最大的一种是 3 格多。
const BODY: f32 = 4.;
/// 名单最多用这么多帧就重定一次，免得转开以后一直留着多余的。
const STALE: u32 = 120;

/// 会画到动态网格的一个视野。
struct Look {
    eye: DVec3,
    /// 以 `eye` 为原点。
    frustum: Frustum,
}

impl Look {
    fn sees(&self, feet: DVec3, reach: f32) -> bool {
        let at = (feet - self.eye).as_vec3();
        let (low, high) = (at - reach, at + reach);
        (self.frustum).intersects_aabb(low.to_array(), high.to_array())
    }
}

/// 水面的平面倒影：生物翻到水面另一边以后在放宽过的视野里。水面有多高这里不知道，
/// 所以翻过去的位置是一条竖线，看它有没有一段落在视野里。
struct Water {
    /// 视野左右下上四个面的法线，朝里，都经过视点。
    sides: [Vec3; 4],
    /// 镜头在水里。刚没到水面时渲染器可能当作还在水上，两边都算。
    submerged: bool,
}

impl Water {
    /// `at` 是脚底相对视点的位置。
    fn mirrors(&self, at: Vec3, reach: f32) -> bool {
        // 水面在镜头和生物之间，或比两者都低（高），倒影离镜头的高度差就不小于生物的；
        // 身子有一截没在水里时差不到两个 `reach`。
        let nearest = at.y.abs() - 2. * reach;
        self.crosses(at, reach, f32::NEG_INFINITY, -nearest)
            || self.submerged && self.crosses(at, reach, nearest, f32::INFINITY)
    }

    /// 过 `at` 的竖线在 `low` 到 `high` 之间有没有一段离视野不到 `reach`。
    fn crosses(&self, at: Vec3, reach: f32, mut low: f32, mut high: f32) -> bool {
        for n in self.sides {
            let flat = n.x * at.x + n.z * at.z + reach;
            if n.y > 0. {
                low = low.max(-flat / n.y);
            } else if n.y < 0. {
                high = high.min(-flat / n.y);
            } else if flat < 0. {
                return false;
            }
        }
        low <= high
    }
}

/// 这一帧画面的各处各看得见哪里。
pub struct Sight {
    eye: DVec3,
    looks: Vec<Look>,
    water: Option<Water>,
}

impl Sight {
    /// 构造时主镜头始终排在首位。副画面复用姿态，不额外触发弹簧求解。
    pub(super) fn drape_budget(&self) -> DrapeBudget {
        DrapeBudget::Camera {
            eye: self.eye,
            frustum: self.looks[0].frustum,
        }
    }

    /// 本机渲染器画 `frame` 时的。天色、档位和潜水状态要先设好。
    pub fn of(gpu: &mut Renderer, game: &VoxelGame, frame: &Frame<'_>) -> Self {
        let size = gpu.render_size().0;
        let mut sight = Self::new(frame.eye, lens(frame, size, SPARE), &game.monitors());
        let noon = DayCycle::new(gpu.time_of_day);
        let Some((voxels, _)) = gpu.voxels() else {
            return sight;
        };
        let tier = voxels.tier();
        if let Some((_, radius)) = tier.shadow_map() {
            let sky = voxels.sky_override.unwrap_or_else(|| noon.state());
            sight.add_shadow(radius, &lights(&sky));
        }
        if tier.layered() && tier.detail().planar > 0. {
            let submerged = game.submerged_at(frame.eye).is_some();
            sight.water = Some(water(frame, size, submerged));
        }
        sight
    }

    /// 主画面、反光面和监控画面。`main` 是主画面的视野。
    pub fn new(eye: DVec3, main: Frustum, monitors: &[Monitor]) -> Self {
        let mut feeds: Vec<Feed> = Vec::new();
        for m in monitors {
            // 渲染器还会按朝向和远近再挑，这里都留着。
            let away = (centre(m.cell) - eye).length();
            let near = away <= f64::from(monitor::REACH) + 1.;
            if let Some(feed) = m.feed().filter(|f| near && !feeds.contains(f)) {
                feeds.push(feed);
            }
        }
        let looks = std::iter::once(Look { eye, frustum: main }).chain(feeds.iter().map(through));
        Self {
            eye,
            looks: looks.collect(),
            water: None,
        }
    }

    /// 近处阴影图照到的盒子，朝着光的那头长三倍，光从 `lights` 里的某一个方向来。
    fn add_shadow(&mut self, radius: f32, lights: &[Vec3]) {
        self.looks.extend(lights.iter().map(|&sun| {
            // 光快到头顶时盒子会换个转法，差一点就转过去了，两种都要盖住。
            let turning = (sun.y - 0.99).abs() < 0.005;
            let turn = if turning { 2f32.sqrt() } else { 1. };
            let area = shadow_matrix(Vec3::ZERO, sun, (radius + LAG) * turn, 1024);
            Look {
                eye: self.eye,
                frustum: Frustum::from_view_proj(area),
            }
        }));
    }

    /// 这只生物离得近或在某个视野里。`loose` 时把它当得大一些，越远越大。
    fn needs(&self, a: &ActorRenderInstance, loose: bool) -> bool {
        let feet = DVec3::from(a.pos);
        let at = (feet - self.eye).as_vec3();
        let away = at.length();
        // 歪倒、转身、迈步都绕着脚底，所以按以脚底为中心的球算。
        let body = (2. * (a.half_width + a.height)).max(BODY);
        let reach = body + if loose { 2. + away / 12. } else { 0. };
        away < MIRROR + reach
            || self.looks.iter().any(|l| l.sees(feet, reach))
            || (self.water.as_ref()).is_some_and(|w| w.mirrors(at, reach))
    }
}

/// 拼网格的名单。运动矢量要求前后两帧是同一批生物，所以名单定得宽一些，
/// 有该画的不在里面时才重定，不是每转一点头就换一批。
#[derive(Default)]
pub struct Keep {
    ids: IdSet,
    age: u32,
    kept: Vec<usize>,
}

impl Keep {
    /// 返回 `actors` 中要画的下标，先后不变，不复制生物本身。
    pub fn pick_indices(&mut self, sight: &Sight, actors: &[ActorRenderInstance]) -> &[usize] {
        self.age += 1;
        let mut rebuild = self.age > STALE;
        self.kept.clear();
        if !rebuild {
            for (i, a) in actors.iter().enumerate() {
                if self.ids.contains(&a.id) {
                    self.kept.push(i);
                } else if sight.needs(a, false) {
                    rebuild = true;
                    break;
                }
            }
        }
        if rebuild {
            self.ids.clear();
            self.kept.clear();
            self.age = 0;
            for (i, a) in actors
                .iter()
                .enumerate()
                .filter(|(_, a)| sight.needs(a, true))
            {
                self.ids.insert(a.id);
                self.kept.push(i);
            }
        }
        &self.kept
    }

    /// 从 `actors` 里挑出要拼网格的，连同各自的姿势，先后不变。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pick(
        &mut self,
        sight: &Sight,
        actors: &[ActorRenderInstance],
        poses: Vec<ActorAnim>,
    ) -> (Vec<ActorRenderInstance>, Vec<ActorAnim>) {
        self.pick_indices(sight, actors)
            .iter()
            .map(|&i| (actors[i].clone(), poses[i]))
            .unzip()
    }
}

/// 格子中心的世界坐标。
fn centre(cell: [i64; 3]) -> DVec3 {
    DVec3::from(cell.map(|v| v as f64)) + 0.5
}

/// 探头的视野，算法与渲染器 `voxel/monitor.rs` 一致。
fn through(feed: &Feed) -> Look {
    let origin = Feed {
        camera: [0; 3],
        ..*feed
    };
    let (offset, forward, up) = origin.lens([0; 2]);
    let far = f32::from(feed.range) + 2.;
    let view = Mat4::perspective_rh(monitor::FOVY, monitor::ASPECT, NEAR, far)
        * Mat4::look_to_rh(Vec3::ZERO, forward, up);
    Look {
        eye: DVec3::from(feed.camera.map(|v| v as f64)) + offset.as_dvec3(),
        frustum: Frustum::from_view_proj(view),
    }
}

/// 横、竖半视野的正切，各放宽 `room` 倍。视角的算法与渲染器的 `fovy` 一致。
fn half(frame: &Frame<'_>, size: [u32; 2], room: Vec2) -> Vec2 {
    let aspect = size[0].max(1) as f32 / size[1].max(1) as f32;
    let half = if frame.fov > 0. {
        (frame.fov.clamp(30., 120.).to_radians() / 2.).tan()
    } else {
        (0.87 / aspect).clamp(0.54, 0.97)
    };
    Vec2::new(half * aspect, half) * room
}

/// 画 `frame` 的视野，以视点为原点。
fn lens(frame: &Frame<'_>, size: [u32; 2], room: Vec2) -> Frustum {
    let half = half(frame, size, room);
    let (fovy, aspect, far) = (2. * half.y.atan(), half.x / half.y, frame.far.max(FAR));
    let view = DMat4::perspective_rh(fovy.into(), aspect.into(), NEAR.into(), far.into())
        * DMat4::look_to_rh(DVec3::ZERO, frame.forward.into(), frame.up.into());
    Frustum::from_view_proj(view.as_mat4())
}

fn water(frame: &Frame<'_>, size: [u32; 2], submerged: bool) -> Water {
    let half = half(frame, size, ROOM);
    let ahead = frame.forward.normalize();
    let right = ahead.cross(frame.up).normalize();
    let up = right.cross(ahead);
    let (x, y) = (ahead * half.x, ahead * half.y);
    Water {
        sides: [x + right, x - right, y + up, y - up].map(Vec3::normalize),
        submerged,
    }
}

/// 这一刻投影子的光可能从哪些方向来：太阳或月亮，交接前后两个都算。
fn lights(sky: &SkyState) -> Vec<Vec3> {
    // 算颜色很贵，方向只跟太阳走，所以颜色只算一次。
    static DAY: OnceLock<Daylight> = OnceLock::new();
    let sun = Vec3::from(sky.sun_dir);
    let mut day = DAY.get_or_init(|| Daylight::of(sky)).clone();
    let mut main = |by_sun| {
        day.by_sun = by_sun;
        day.turn(sun);
        day.main.dir
    };
    let up = (sun.y > -HANDOVER).then(|| main(true));
    let down = (sun.y < HANDOVER).then(|| main(false));
    up.into_iter().chain(down).collect()
}

#[cfg(test)]
mod tests;
