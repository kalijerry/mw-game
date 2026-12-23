//! 三维声场契约：全景声模式、听者正交基姿态与混音器空间接口。
//!
//! 坐标系与 `mw-player::Look` 保持一致：`yaw = 0` 朝 `-Z`，`yaw` 增大向右转，`pitch` 向上为正；
//! 正交基满足 `up = right × forward`。

use crate::{registry::clamp_unit, Mixer, Surroundings};

/// 退化向量判定阈值。
pub(crate) const EPS: f32 = 1e-6;

/// 全景声空间渲染模式，供下游音频输出层选择立体声、双耳三维或多声道环绕路径。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpatialMode {
    /// 自动模式：双声道设备采用双耳三维渲染，多声道设备采用环绕解码。
    #[default]
    Auto,
    /// 双耳三维渲染，适合耳机收听。
    Binaural,
    /// 多声道环绕解码。
    Surround,
    /// 经典立体声声像。
    Stereo,
}

impl SpatialMode {
    /// 全部空间音频渲染模式，顺序与设置页一致。
    pub const ALL: [Self; 4] = [Self::Auto, Self::Binaural, Self::Surround, Self::Stereo];

    /// 配置与序列化使用的稳定键名。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Binaural => "binaural",
            Self::Surround => "surround",
            Self::Stereo => "stereo",
        }
    }

    /// 按稳定键名解析渲染模式；未知键返回 `None`，调用方可用 `unwrap_or_default` 回退为 [`Self::Auto`]。
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "auto" => Some(Self::Auto),
            "binaural" => Some(Self::Binaural),
            "surround" => Some(Self::Surround),
            "stereo" => Some(Self::Stereo),
            _ => None,
        }
    }
}

/// 听者的三维正交基姿态，满足 `up = right × forward`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListenerPose {
    /// 听者正前方单位向量。
    pub forward: [f32; 3],
    /// 听者右手方向单位向量。
    pub right: [f32; 3],
    /// 听者头顶方向单位向量。
    pub up: [f32; 3],
}

impl Default for ListenerPose {
    fn default() -> Self {
        Self {
            forward: [0.0, 0.0, -1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
        }
    }
}

impl ListenerPose {
    /// 由偏航与俯仰角（弧度）构造姿态；`yaw = 0` 朝 `-Z`，`yaw` 增大右转，`pitch` 抬头为正。
    /// 非有限输入回退为 `0.0`。
    pub fn from_look(yaw: f32, pitch: f32) -> Self {
        let yaw = if yaw.is_finite() { yaw } else { 0.0 };
        let pitch = if pitch.is_finite() { pitch } else { 0.0 };
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        Self {
            forward: [sy * cp, sp, -cy * cp],
            right: [cy, 0.0, sy],
            up: [-sy * sp, cp, cy * sp],
        }
    }

    /// 由水平右手方向向量 `(x, z)` 构造水平姿态（兼容旧 `set_right` 接口）。
    /// 非有限或零向量回退为默认姿态。
    pub fn from_right_xz(right: [f32; 2]) -> Self {
        let Some([cx, _, cz]) = safe_normalize([right[0], 0.0, right[1]]) else {
            return Self::default();
        };
        Self {
            forward: [cz, 0.0, -cx],
            right: [cx, 0.0, cz],
            up: [0.0, 1.0, 0.0],
        }
    }

    /// 由给定基向量安全归一化并正交化；遇到 `NaN`/`Inf` 或退化前向向量时回退为默认姿态。
    pub fn from_basis(forward: [f32; 3], right: [f32; 3], up: [f32; 3]) -> Self {
        let Some(f) = safe_normalize(forward) else {
            return Self::default();
        };
        let proj = dot(right, f);
        let orth_r = [
            right[0] - f[0] * proj,
            right[1] - f[1] * proj,
            right[2] - f[2] * proj,
        ];
        let r = safe_normalize(orth_r)
            .or_else(|| safe_normalize(cross(f, up)))
            .unwrap_or_else(|| {
                let fallback = if f[1].abs() > 0.9 {
                    [0.0, 0.0, 1.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                safe_normalize(cross(f, fallback)).unwrap_or([1.0, 0.0, 0.0])
            });
        let Some(u) = safe_normalize(cross(r, f)) else {
            return Self::default();
        };
        Self {
            forward: f,
            right: r,
            up: u,
        }
    }

    /// 返回右手方向的水平分量 `(x, z)`。
    pub(crate) fn right_xz(self) -> [f32; 2] {
        [self.right[0], self.right[2]]
    }
}

/// 混音器内部维护的空间上下文状态。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SpatialState {
    pub(crate) listener: Option<[f64; 3]>,
    pub(crate) pose: ListenerPose,
    pub(crate) surroundings: Surroundings,
    pub(crate) enclosure: f32,
    pub(crate) mode: SpatialMode,
}

impl Mixer {
    /// 设置听者三维正交基姿态。
    pub fn set_orientation(&mut self, pose: ListenerPose) {
        self.spatial.pose = ListenerPose::from_basis(pose.forward, pose.right, pose.up);
    }

    /// 按偏航与俯仰角（弧度）设置听者朝向，与 `mw-player::Look` 手性一致。
    pub fn set_look(&mut self, yaw: f32, pitch: f32) {
        self.spatial.pose = ListenerPose::from_look(yaw, pitch);
    }

    /// 设置听者所在空间的封闭度（`0.0..=1.0`，`NaN` 视为 `0.0`）。
    pub fn set_enclosure(&mut self, enclosure: f32) {
        self.spatial.enclosure = clamp_unit(enclosure);
    }

    /// 设置全景声空间渲染模式。
    pub fn set_spatial_mode(&mut self, mode: SpatialMode) {
        self.spatial.mode = mode;
    }

    /// 读取当前全景声空间渲染模式。
    pub fn spatial_mode(&self) -> SpatialMode {
        self.spatial.mode
    }
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn safe_normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    if !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite() {
        return None;
    }
    let len = v[0].hypot(v[2]).hypot(v[1]);
    if !len.is_finite() || len <= EPS {
        return None;
    }
    let out = [v[0] / len, v[1] / len, v[2] / len];
    (out[0].is_finite() && out[1].is_finite() && out[2].is_finite()).then_some(out)
}
