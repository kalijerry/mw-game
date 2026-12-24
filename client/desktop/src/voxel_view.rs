//! 体素局的画面：材质包到纹理数组、准星目标的线框和裂纹、屏幕上的提示。

mod breach;
mod crack;
mod enable;
mod fit;
#[cfg(feature = "factory")]
pub use breach::{gap_cubes, set_breach};
#[cfg(target_os = "macos")]
pub use crack::build_cracks;
pub use crack::{clear_crack, local_dig, set_crack, set_cracks};
pub use enable::{enable, install, prepare, source, Prepared};

use glam::DVec3;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::Renderer;
use mw_play::FrameOutput;
use mw_scene::scene::outline::{self, LocalBox};
use mw_scene::scene::Cube;
use mw_scene::voxel::rain::RainCover;
use mw_scene::voxel::sky::{SkyState, Weather};
use mw_world::{Coord, Precipitation};

/// 每帧重算几行能不能淋到雨；一圈 32 行，八帧轮完。
const RAIN_ROWS: i32 = 4;

/// 游戏中换光影档位。失败时画面仍是原来那档。
pub fn set_shaders(gpu: &mut Renderer, tier: Tier) -> Result<(), String> {
    gpu.set_shader_pack(&ShaderPack::load(None, tier))
}

/// 雾跟着流式加载的视距走：远处的粗网格不会停在雾带里半透明地飘着，
/// 在加载边缘之前就已完全融进天空色。
pub fn fit_fog(gpu: &mut Renderer, radius_chunks: i32) {
    let reach = radius_chunks as f32 * 16.;
    let near = [reach * 0.55, reach * 0.9];
    let near = crate::far_view::fog(radius_chunks).unwrap_or(near);
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.fog = near;
    }
}

/// 把一帧的网格交给渲染器。返回附着空间有没有送来新网格。
pub fn upload(gpu: &mut Renderer, game: &mut mw_play::VoxelGame, out: &mut FrameOutput) -> bool {
    gpu.follow(out.camera.eye);
    crate::voxel_grid::update(gpu, game, out);
    let sight = gpu.voxels().map_or(0., |(v, _)| v.fog[1]);
    let spaces = game.space_draws(out.camera.eye, sight);
    let hulls = game.dry_hulls();
    let news = spaces.frames.iter().any(|s| !s.meshes.is_empty());
    if let Some((voxels, device)) = gpu.voxels() {
        for key in out.removed.drain(..) {
            voxels.remove(key.map(i64::from));
        }
        if !out.meshes.is_empty() {
            voxels.know_liquids(&game.liquid_tiles());
        }
        voxels.upload(device, &out.meshes);
        for id in spaces.gone {
            voxels.remove_space(id);
        }
        voxels.set_dry_hulls(&hulls, out.camera.eye);
        for s in spaces.frames {
            s.removed
                .iter()
                .for_each(|k| voxels.remove_space_chunk(s.id, *k));
            if let Some(ring) = s.bend {
                voxels.bend_space(device, s.id, ring);
            }
            voxels.upload_space(device, s.id, &s.meshes);
            if s.hidden {
                voxels.hide_space(s.id);
            } else {
                voxels.place_space(device, s.id, s.place, s.cut);
            }
        }
    }
    news
}

/// 站在附着空间上时，瞄准的那一格的线框，跟着空间一起歪。
pub fn space_marks(game: &mw_play::VoxelGame) -> Vec<(Cube, glam::Quat)> {
    let Some(aim) = game.space_aim() else {
        return Vec::new();
    };
    let mut cubes = Vec::new();
    trace(aim.cell, &aim.groups, &mut cubes);
    let turned = |c: Cube| {
        let (center, size, turn) = aim.put(c.center, c.size);
        let (center, size) = (center.to_array(), size.to_array());
        (Cube { center, size, ..c }, turn)
    };
    cubes.into_iter().map(turned).collect()
}

/// 目标方块沿实际形状的细线框。
pub fn marks(out: &FrameOutput, game: &mw_play::VoxelGame) -> Vec<Cube> {
    let mut cubes = Vec::new();
    let Some(hit) = out.target else {
        return cubes;
    };
    let cell = hit.cell.to_array();
    trace(cell, &game.outline_groups(cell), &mut cubes);
    cubes
}

/// 画一格的线框。
fn trace(cell: [Coord; 3], groups: &[Vec<LocalBox>], cubes: &mut Vec<Cube>) {
    for boxes in groups {
        outline::outline(cell, boxes, cubes);
    }
}

/// 停工机器头顶的小色块：红缺电、黄缺料、橙输出堵塞、紫等级不够、灰没配方、蓝开关停机。
#[cfg(feature = "factory")]
pub fn stall_cubes(stalls: &[(mw_world::BlockPos, mw_play::stall_marks::StallKind)]) -> Vec<Cube> {
    use mw_play::stall_marks::StallKind as K;
    stalls
        .iter()
        .map(|&(p, kind)| {
            let color = match kind {
                K::NoPower => 0xff4a3c,
                K::Missing => 0xffd23c,
                K::Blocked | K::PipeJam => 0xff8a1e,
                K::TierTooLow => 0xb46cff,
                K::Idle => 0x9aa4ad,
                K::Switched => 0x4aa8ff,
            };
            Cube {
                center: [p.x as f64 + 0.5, p.y as f64 + 1.3, p.z as f64 + 0.5],
                size: [0.18; 3],
                color,
                glow: 1.,
            }
        })
        .collect()
}

/// 改过的进出面贴一块色片：蓝只进、橙只出、红关闭。进出都行的面不贴。
#[cfg(feature = "factory")]
pub fn face_cubes(marks: &[mw_play::FaceMark]) -> Vec<Cube> {
    use mw_play::{FaceMode, FACE_STEPS};
    let mut out = Vec::new();
    for m in marks {
        for (face, step) in FACE_STEPS.iter().enumerate() {
            let color = match FaceMode::of(m.faces, face) {
                FaceMode::Both => continue,
                FaceMode::In => 0x4aa8ff,
                FaceMode::Out => 0xff8a1e,
                FaceMode::Closed => 0xff4a3c,
            };
            out.push(Cube {
                center: std::array::from_fn(|i| m.cell[i] as f64 + 0.5 + step[i] as f64 * 0.51),
                size: std::array::from_fn(|i| if step[i] == 0 { 0.34 } else { 0.03 }),
                color,
                glow: 1.,
            });
        }
    }
    out
}

/// 沿方框的十二条棱摆小点，标出框选和蓝图的范围。
pub fn outline_cubes(min: [Coord; 3], max: [Coord; 3]) -> Vec<Cube> {
    let lo = min.map(|v| v as f64);
    let hi = max.map(|v| v as f64 + 1.);
    let mut out = Vec::new();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let steps = ((hi[axis] - lo[axis]) * 2.) as u32;
        for corner in [
            [lo[u], lo[v]],
            [lo[u], hi[v]],
            [hi[u], lo[v]],
            [hi[u], hi[v]],
        ] {
            for i in 0..=steps {
                let mut center = [0.; 3];
                center[axis] = lo[axis] + i as f64 * 0.5;
                (center[u], center[v]) = (corner[0], corner[1]);
                out.push(Cube {
                    center,
                    size: [0.07; 3],
                    color: 0x7fe0ff,
                    glow: 1.,
                });
            }
        }
    }
    out
}

/// 各档都把液面画得比液体本身低这么多。
const LIQUID_DROP: f32 = 0.1;

/// 游戏里的天气画面：换天气时慢慢过渡，并记着相机周围哪里能淋到雨。
#[derive(Default)]
pub struct WeatherView {
    /// 非空时天气钉在这一种上：自然换天气会把景观场景换没。
    pub held: Option<&'static str>,
    /// 只要雨天的云和湿气，不画雨丝（光影景观对比图的画法）。
    pub dry: bool,
    now: Option<Weather>,
    cover: RainCover,
}

/// 单帧天气过渡后的通用输出快照（供 `wgpu` 与原生 `Metal` 双后端复用）。
pub(crate) struct WeatherStep {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) now: Weather,
    pub(crate) sky: SkyState,
    pub(crate) rain: f32,
    pub(crate) cloud_clock: f64,
    pub(crate) fresh: bool,
}

impl WeatherView {
    /// 推进天气过渡并按需刷新 `RainCover`（不依赖具体图形后端）。
    pub(crate) fn step(&mut self, game: &mw_play::VoxelGame, eye: DVec3, dt: f32) -> WeatherStep {
        let env = game.environment_view();
        let mut goal = Weather::of(&env);
        // 镜头所在处下雪或什么都不下时，地面不打湿。
        if precipitation_near(game, eye) != Precipitation::Rain {
            goal.wet = 0.;
        }
        let fresh = self.now.is_none();
        let now = self.now.map_or(goal, |w| w.toward(goal, dt));
        self.now = Some(now);
        if now.rain > 0. {
            // 天光照得进水里，雨落不进去。
            let open = |cell: [Coord; 3]| {
                Some(game.light_at(cell.into())?.sky == 15 && game.liquid_top(cell).is_none())
            };
            let sink = |[x, y, z]: [Coord; 3]| {
                let top = game.liquid_top([x, y - 1, z]);
                top.map_or(0., |top| y as f32 - top + LIQUID_DROP)
            };
            let kind = |x, z| game.precipitation_at(x, z);
            self.cover
                .refresh(eye.to_array(), RAIN_ROWS, open, sink, kind);
        } else {
            self.cover.clear();
        }
        let rain = if self.dry { 0. } else { now.rain };
        WeatherStep {
            now,
            sky: SkyState::with_weather(&env, now),
            rain,
            cloud_clock: env.sim_ms as f64 / 1000.,
            fresh,
        }
    }

    /// 只读访问当前相机周围的 `RainCover` 高度与雪位图。
    #[cfg(target_os = "macos")]
    pub(crate) fn cover(&self) -> &RainCover {
        &self.cover
    }

    /// 每帧调用。第一帧直接用当前天气，之后按 `dt` 秒过渡。
    pub fn update(&mut self, gpu: &mut Renderer, game: &mw_play::VoxelGame, eye: DVec3, dt: f32) {
        let step = self.step(game, eye, dt);
        if let Some((voxels, _)) = gpu.voxels() {
            voxels.sky_override = Some(step.sky);
            voxels.set_cloud_clock(step.cloud_clock, step.fresh);
            voxels.set_rain(step.rain, &self.cover, eye.y as f32);
        }
    }
}

/// 镜头所在处下什么。
pub fn precipitation_near(game: &mw_play::VoxelGame, eye: DVec3) -> Precipitation {
    let cell = mw_player::cell_at(eye);
    game.precipitation_at(cell.x, cell.z).at_height(cell.y)
}

/// 告诉渲染器镜头 `eye` 是不是在水里。`eye` 要给真正画画面的位置，第三人称和指挥台的镜头不在玩家眼睛上。
pub fn set_submerged(gpu: &mut Renderer, game: &mw_play::VoxelGame, eye: DVec3) {
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_submerged(game.submerged_at(eye));
        voxels.set_in_lava(game.head_in_lava(eye));
    }
}

/// 把环境快照转换为天空与日光参数交给体素渲染器，天气不过渡，也不画雨。检查和测速用。
pub fn set_environment(gpu: &mut Renderer, env: &mw_world::environment::EnvironmentView) {
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.sky_override = Some(SkyState::from_environment(env));
    }
}

/// 大型设备的光束、池水蓝光、白汽和监控屏交给渲染器，`dt` 是离上一帧的秒数。每帧调用。
pub fn set_spectacles(gpu: &mut Renderer, game: &mw_play::VoxelGame, dt: f32) {
    gpu.set_monitors(game.monitors());
    if let Some((voxels, _)) = gpu.voxels() {
        let (beams, plumes) = game.spectacles();
        voxels.set_energy(&beams);
        voxels.set_plumes(&plumes, dt);
    }
}
