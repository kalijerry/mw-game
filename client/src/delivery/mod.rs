//! 驱动桌面后端和独立回放的同一份只读场景。画面序号和资源序号独立推进。
mod catalog;
mod codec;
pub mod materials;
mod resources;
pub mod tape;
#[cfg(test)]
mod tests;

use crate::scene::{fovy, Frame, CAMERA_JUMP, DEFAULT_FAR};
use crate::voxel::actors::ActorRenderInstance;
pub use catalog::{Catalog, Reject};
use mw_world::environment::EnvironmentView;
pub use resources::{Batch, Changes, MeshVersion, SpaceDraws, SpaceFrame};
use serde::{Deserialize, Serialize};

/// 录制格式和场景输入的主版本。
pub const VERSION: u32 = 1;

/// 世界切换后递增代次。只有资源提交才推进 sequence。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Stamp {
    pub world: u64,
    pub sequence: u64,
}

/// 旧宿主可按自己的坐标和深度约定构造矩阵。原点在世界 x、z 轴上，以格为单位。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub eye: [f64; 3],
    pub forward: [f32; 3],
    pub up: [f32; 3],
    pub fov_degrees: f32,
    pub far: f32,
    pub origin: [i64; 2],
    pub size: [u32; 2],
}

impl Camera {
    pub fn drawn(frame: &Frame<'_>, origin: [i64; 2], size: [u32; 2]) -> Self {
        let aspect = size[0].max(1) as f32 / size[1].max(1) as f32;
        Self {
            eye: frame.eye.into(),
            forward: frame.forward.into(),
            up: frame.up.into(),
            fov_degrees: if frame.fov > 0. {
                frame.fov.clamp(30., 120.)
            } else {
                fovy(0., aspect).to_degrees()
            },
            far: if frame.far > 0. {
                frame.far
            } else {
                DEFAULT_FAR
            },
            origin,
            size,
        }
    }
}

/// 模拟来自当前权威快照，表现时间来自实际绘制帧。两者在暂停时可不同。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub resources: Stamp,
    pub frame: u64,
    pub view: Camera,
    /// 首帧、跳帧、传送、换世界、重设原点或尺寸变化后为 None。
    pub previous: Option<Camera>,
    pub seconds: f32,
    pub dt: f32,
    pub sim_ms: u64,
    pub day_index: u64,
    pub phase_ms: u64,
    pub day_length_ms: u64,
    pub day_fraction: f32,
    pub weather: String,
    /// 实际过渡后的天空与降雨，包含当地降水和遮蔽的影响。
    pub visual_weather: crate::voxel::sky::Weather,
    pub precipitation: u8,
    pub wetness: u8,
    pub sky_light_penalty: u8,
    pub thunder: bool,
}

/// 每次成功提交后才记住本帧。仅上传或提交失败时调用 invalidate。
#[derive(Default)]
pub struct History {
    frame: u64,
    last: Option<(u64, Camera)>,
}

impl History {
    pub fn invalidate(&mut self) {
        self.last = None;
    }

    pub fn prepare(
        &self,
        resources: Stamp,
        view: Camera,
        env: &EnvironmentView,
        seconds: f32,
        dt: f32,
        day_fraction: f32,
    ) -> Moment {
        let previous = self
            .last
            .filter(|(w, p)| {
                *w == resources.world
                    && p.size == view.size
                    && p.origin == view.origin
                    && glam::DVec3::from(p.eye).distance(view.eye.into()) <= CAMERA_JUMP
            })
            .map(|(_, p)| p);
        Moment {
            resources,
            frame: self.frame + 1,
            view,
            previous,
            seconds,
            dt,
            sim_ms: env.sim_ms,
            day_index: env.day_index,
            phase_ms: env.phase_ms,
            day_length_ms: env.day_length_ms,
            day_fraction,
            weather: env.weather.clone(),
            visual_weather: crate::voxel::sky::Weather::of(env),
            precipitation: env.precipitation,
            wetness: env.wetness,
            thunder: env.thunder,
            sky_light_penalty: env.sky_light_penalty,
        }
    }

    pub fn submitted(&mut self, moment: &Moment) {
        self.last = Some((moment.resources.world, moment.view));
        self.frame = moment.frame;
    }
}

/// 一次提交期间只借用游戏已有的数组。移动实例每帧替换，区块和灯走 Batch。
pub struct Picture<'a> {
    pub moment: &'a Moment,
    pub actors: &'a [ActorRenderInstance],
    pub scene: &'a Frame<'a>,
}

/// 与设备能力分开声明，防止把未做的测量当作零。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    pub materials: bool,
    pub spaces: bool,
    pub visibility_receipt: bool,
}

/// 对给定目标集合的实际核对结果，不能从相机或区块数量猜测已画完。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    pub resident: usize,
    pub all_uploaded: bool,
    pub all_drawn_or_culled: bool,
}

/// 回执表示宿主已接受，和图形设备完成执行分开。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub resources: Stamp,
    pub frame: u64,
    pub capabilities: Capabilities,
    pub coverage: Option<Coverage>,
}
