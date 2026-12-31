//! 着色器包可提供 voxel.wgsl、入门档 voxel_low.wgsl 和高档 voxel_high.wgsl；缺了或校验不过退回内置基础档。
//!
//! Chunk origins arrive in a read-only storage buffer at `@group(2) @binding(0)`
//! (`array<vec4<f32>>`), indexed by the vertex stage's `instance_index`; every
//! chunk is drawn with its own first instance. 动态模型的原点恒为 0，世界坐标已预烘焙进顶点。
//! `@group(2) @binding(1)` 是这些区块所在格子的摆放（`Space { now, was }` 两个 `mat4x4<f32>`，
//! 格子坐标到世界坐标，这一帧和上一帧）。静止世界恒为单位矩阵；会转动的结构不是，所以包要
//! 用 `now` 换算顶点和法线，包括 `shadow_vs`，不换算时会动的结构会画在错误的地方。
//! `shadow_vs` 不保证每帧执行（阴影图按滞回与脏标志缓存复用），高阶着色器包不应在
//! `shadow_vs` 中依赖随时间逐帧变化的顶点位移。
//! 背对相机或太阳的整组方块面不会提交。除了草叶摆动（见 `facing.rs` 的余量）和液面起伏，
//! 着色器包不能再移动顶点，否则会缺面。
//! `part_vs` 与 `part_shadow_vs` 画会动的机器部件，姿态从第 3 到 6 号顶点属性来；包可以不提供，
//! 那样机器照常显示，只缺会动的部件。合批的生物只有内置着色器会画（`creature_vs` 等），资源包的改走动态模型。
//! `range.w` 是贴图细节偏移，超分低分辨率绘制时为负，否则为 0。像素运动信息由渲染器生成，包无需输出。
use std::path::Path;
macro_rules! forward_with {
    ($sampling:literal) => {
        concat!(
            include_str!("voxel.wgsl"),
            include_str!("shaders/atlas.wgsl"),
            include_str!("shaders/creature_pose.wgsl"),
            include_str!("shaders/creature.wgsl"),
            include_str!("shaders/dry_hull.wgsl"),
            include_str!($sampling),
            include_str!("shaders/flame_shape.wgsl"),
            include_str!("shaders/flame.wgsl")
        )
    };
}
pub const BUILTIN: &str = forward_with!("shaders/tile_smooth.wgsl");
const FAST_RASTER: &str = forward_with!("shaders/tile_fast.wgsl");
/// 各档由各效果的文件拼成。天空和方块着色共用，后面的文件给出这一档自己的阴影和云。
macro_rules! shared_with {
    ($($own:literal),+) => {
        concat!(
            include_str!("shaders/frame.wgsl"),
            include_str!("shaders/sky.wgsl"),
            include_str!("shaders/surface.wgsl"),
            include_str!("shaders/atlas.wgsl"),
            include_str!("shaders/creature_pose.wgsl"),
            include_str!("shaders/creature.wgsl"),
            include_str!("shaders/dry_hull.wgsl"),
            include_str!("shaders/tile_smooth.wgsl"),
            include_str!("shaders/flame_shape.wgsl"),
            include_str!("shaders/flame.wgsl"),
            include_str!("shaders/light.wgsl"),
            include_str!("shaders/water.wgsl"),
            $(include_str!($own)),+
        )
    };
}
/// 四个分层档共用画法，远处的阴影用 `sun_far.wgsl`，其余在 `shaders/top/` 里。各档只差取样次数表和 [`Detail`](super::detail::Detail)。
macro_rules! layered_with {
    ($steps:literal) => {
        shared_with!(
            $steps,
            "shaders/sun_far.wgsl",
            "shaders/top/sun_shadow.wgsl",
            "shaders/clouds.wgsl",
            "shaders/top/material.wgsl",
            "shaders/top/relief.wgsl",
            "shaders/top/relief_smooth.wgsl",
            "shaders/top/daylight.wgsl",
            "shaders/top/sky.wgsl",
            "shaders/top/clouds.wgsl",
            "shaders/top/clouds_high.wgsl",
            "shaders/top/clouds_weather.wgsl",
            "shaders/top/clouds_mid.wgsl",
            "shaders/top/shade.wgsl",
            "shaders/top/mirror.wgsl",
            "shaders/top/received.wgsl",
            "shaders/top/voxel_trace.wgsl",
            "shaders/top/voxel_grid.wgsl",
            "shaders/top/movers.wgsl",
            "shaders/top/reflection_hiz.wgsl",
            "shaders/top/reflection_projection.wgsl",
            "shaders/top/path_reuse.wgsl",
            "shaders/top/hit_types.wgsl",
            "shaders/top/hit_history.wgsl",
            "shaders/top/reflection.wgsl",
            "shaders/top/reflection_lobe.wgsl",
            "shaders/top/reflection_history.wgsl",
            "shaders/top/indirect.wgsl",
            "shaders/top/contact.wgsl",
            "shaders/top/clear.wgsl",
            "shaders/top/solid.wgsl",
            "shaders/top/cast.wgsl",
            "shaders/top/creature.wgsl",
            "shaders/top/leafage.wgsl",
            "shaders/top/puddles.wgsl",
            "shaders/top/flame.wgsl",
            "shaders/top/panel_light.wgsl",
            "shaders/top/lamps.wgsl",
            "shaders/top/lamps_more.wgsl",
            "shaders/top/lamps_budget.wgsl",
            "shaders/top/local_lights.wgsl",
            "shaders/top/light.wgsl",
            "shaders/top/water_body.wgsl",
            "shaders/top/water.wgsl",
            "shaders/top/water_below.wgsl",
            "shaders/top/water_echo.wgsl",
            "shaders/top/water_run.wgsl",
            "shaders/top/water_far.wgsl",
            "shaders/top/water_glint.wgsl",
            "shaders/top/water_mirror.wgsl",
            "shaders/top/water_planar.wgsl",
            "shaders/top/water_rain.wgsl",
            "shaders/top/water_refract.wgsl",
            "shaders/top/clear_marks.wgsl",
            "shaders/top/clear_cracks.wgsl",
            "shaders/top/clear_echo.wgsl",
            "shaders/top/clear_body.wgsl",
            "shaders/top/glass_frame.wgsl",
            "shaders/top/clear_glass.wgsl",
            "shaders/top/clear_thick.wgsl",
            "shaders/top/stained.wgsl",
            "shaders/top/air.wgsl",
            "shaders/top/air_physical.wgsl",
            "shaders/top/air_beams.wgsl",
            "shaders/top/air_clouds.wgsl",
            "shaders/top/water_caustic.wgsl",
            "shaders/top/water_sunk.wgsl"
        )
    };
}
pub const BUILTIN_LOW: &str = layered_with!("shaders/top/steps_low.wgsl");
pub const BUILTIN_MEDIUM: &str = layered_with!("shaders/top/steps_medium.wgsl");
pub const BUILTIN_HIGH: &str = layered_with!("shaders/top/steps_high.wgsl");
pub const BUILTIN_TOP: &str = layered_with!("shaders/top/steps_top.wgsl");
/// Entry points every pack must provide.
pub const ENTRY_POINTS: [&str; 5] = ["vs", "opaque", "translucent", "sky_vs", "sky_fs"];
/// Extra entry point the shadowed tiers must provide for the shadow pass.
pub const SHADOW_ENTRY_POINTS: [&str; 1] = ["shadow_vs"];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Baseline,
    /// 入门显卡和核显：和最高档同一套天空、雾色和材质，取样最少，水面只映天空，见 [`Tier::detail`]。
    Low,
    /// 和最高档同一套天空、雾和材质，不追踪光线，不在画面里找倒影，见 [`Tier::detail`]。
    Medium,
    /// 和最高档同一套画法，取样少、贴图小，见 [`Tier::detail`]。
    High,
    /// 画质优先：先画几何和材质，再逐像素打光。单采样，要配时域抗锯齿。
    Top,
}
impl Tier {
    /// 内置着色器是不是先写几何贴图再打光的那套画法。
    pub fn layered(self) -> bool {
        self != Self::Baseline
    }

    /// 阴影图的边长（纹素）和覆盖半径（格）；基础档没有阴影图。
    pub fn shadow_map(self) -> Option<(u32, f32)> {
        match self {
            Self::Baseline => None,
            Self::Low => Some((1024, 48.)),
            Self::Medium | Self::High | Self::Top => Some((2048, super::shadow::RADIUS)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ShaderPack {
    pub source: String,
    pub tier: Tier,
    /// Where the source came from, for logs.
    pub origin: String,
    /// 只有随程序带的着色器能启用额外的渲染功能。
    builtin: Option<Caps>,
}
/// 着色器包用到的渲染器功能。资源包自带的着色器不认识这些功能，一律没有。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// 能写线性亮度，交给后处理做泛光、曝光和色调映射。
    pub linear: bool,
    /// 天空读预先画好的立体云图。
    pub cloud_sheet: bool,
    /// 另有一张覆盖远处的阴影图。
    pub far_shadow: bool,
    /// 不透明物体先写几何贴图，再统一打光；场景固定单采样、线性亮度。
    pub deferred: bool,
    /// 快速光栅固定单采样，允许第一人称模型直接画进场景。
    pub fast_raster: bool,
}
impl Caps {
    /// 内置的低档以上。光柱按雾计算，见 `air.rs`。
    pub(super) const LAYERED: Self = Self {
        linear: true,
        cloud_sheet: true,
        far_shadow: true,
        deferred: true,
        fast_raster: false,
    };
}
impl ShaderPack {
    pub fn builtin() -> Self {
        Self::builtin_for(Tier::Baseline)
    }

    /// 单次取色的内置基础档。与资源包及普通基础档分开选择。
    pub fn fast_raster() -> Self {
        Self {
            source: FAST_RASTER.into(),
            tier: Tier::Baseline,
            origin: "内置快速光栅".into(),
            builtin: Some(Caps {
                fast_raster: true,
                ..Caps::default()
            }),
        }
    }

    pub fn builtin_low() -> Self {
        Self::builtin_for(Tier::Low)
    }
    pub fn builtin_high() -> Self {
        Self::builtin_for(Tier::High)
    }

    pub fn builtin_medium() -> Self {
        Self::builtin_for(Tier::Medium)
    }

    pub fn builtin_top() -> Self {
        Self::builtin_for(Tier::Top)
    }

    /// 是不是随程序带的。
    pub fn is_builtin(&self) -> bool {
        self.builtin.is_some()
    }

    /// 渲染器能为这个包做哪些事。
    pub fn caps(&self) -> Caps {
        self.builtin.unwrap_or_default()
    }

    pub fn builtin_for(tier: Tier) -> Self {
        let (source, origin) = match tier {
            Tier::Baseline => (BUILTIN, "内置基础档"),
            Tier::Low => (BUILTIN_LOW, "内置低档"),
            Tier::Medium => (BUILTIN_MEDIUM, "内置标准档"),
            Tier::High => (BUILTIN_HIGH, "内置高档"),
            Tier::Top => (BUILTIN_TOP, "内置最高档"),
        };
        let source: &str = &super::reflection_history::source(source, tier);
        let caps = if tier.layered() {
            Caps::LAYERED
        } else {
            Caps::default()
        };
        Self {
            source: budget::source(tier, source),
            tier,
            origin: origin.into(),
            builtin: Some(caps),
        }
    }

    /// Reads `want` from `dir`, or the baseline when that tier is missing there.
    /// 标准档和最高档的通道和着色器绑得紧，只有内置的。
    pub fn load(dir: Option<&Path>, want: Tier) -> Self {
        let Some(dir) = dir.filter(|_| !matches!(want, Tier::Medium | Tier::Top)) else {
            return Self::builtin_for(want);
        };
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let candidates = [
            match want {
                Tier::Baseline | Tier::Medium | Tier::Top => None,
                Tier::Low => Some(("voxel_low.wgsl", want)),
                Tier::High => Some(("voxel_high.wgsl", want)),
            },
            Some(("voxel.wgsl", Tier::Baseline)),
        ];
        for (name, tier) in candidates.into_iter().flatten() {
            if let Some(source) = read(name).filter(|s| has_entry_points(s, tier)) {
                return Self {
                    source,
                    tier,
                    origin: format!("{}/{name}", dir.display()),
                    builtin: None,
                };
            }
        }
        Self::builtin_for(want)
    }
}
pub fn has_entry_points(source: &str, tier: Tier) -> bool {
    let extra: &[&str] = if tier.shadow_map().is_some() {
        &SHADOW_ENTRY_POINTS
    } else {
        &[]
    };
    ENTRY_POINTS
        .iter()
        .chain(extra)
        .all(|e| source.contains(&format!("fn {e}")))
}
mod budget;
