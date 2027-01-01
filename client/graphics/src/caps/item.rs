//! 画质项的名单。每项的内容在同名文件里，这里只有顺序和对应关系。
use super::{Channels, Level};
use crate::Renderer;

mod actor_shadows;
mod clouds_fog;
mod hand_light;
mod indirect_light;
mod lamp_shadows;
mod material_detail;
mod shadows;
mod sky;
mod voxel_range;
mod voxel_reflection;
mod water;

pub use hand_light::MOVING_LIGHT_LIMIT;

/// 一项可以单独调的画质。植被和粒子有自己的设置，不在这里。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    /// 太阳阴影。
    Shadows,
    /// 云和雾。
    CloudsFog,
    /// 水面。
    Water,
    /// 材质凹凸和墙角暗处。
    MaterialDetail,
    /// 体素网格近景范围和远距遮挡。
    VoxelRange,
    /// 体素反射。
    VoxelReflection,
    /// 没分到阴影图的灯，用体素网格查遮挡。
    LampShadows,
    /// 探针间接光。
    IndirectLight,
    /// 手持和掉落的发光物照亮周围。
    HandLight,
    /// 生物、玩家和机器部件挡灯光。
    ActorShadows,
}

/// 一项做到哪一步了。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    /// 还没做，选了也不生效。
    Planned,
    /// 做了，但只能跟着档位走。
    WithTier,
    /// 能单独升降。
    Alone,
}

/// 一项画质的说明。
#[derive(Clone, Copy)]
pub struct Spec {
    /// 存盘和对照用的名字。
    pub key: &'static str,
    /// 只分开和关。
    pub switch: bool,
    /// 六档预设，依次是最低、低、标准、高、最高、影视。
    pub preset: [Level; 6],
    /// 开着至少要有的通道。
    pub needs: Channels,
    /// 做到哪一步。做完单独升降后改成 [`Ready::Alone`]。
    pub ready: Ready,
    /// 轻量画法最高能到哪一级。
    pub lite: Level,
    /// 升高时多占什么资源。
    pub cost: &'static str,
    /// 渲染器现在是不是真的在画它。查实际装着的东西，不查档位。
    pub running: fn(&Renderer) -> bool,
}

impl Item {
    /// 全部，按固定顺序。
    pub const ALL: [Self; 10] = [
        Self::Shadows,
        Self::CloudsFog,
        Self::Water,
        Self::MaterialDetail,
        Self::VoxelRange,
        Self::VoxelReflection,
        Self::LampShadows,
        Self::IndirectLight,
        Self::HandLight,
        Self::ActorShadows,
    ];

    /// 这一项的说明。
    pub const fn spec(self) -> &'static Spec {
        match self {
            Self::Shadows => &shadows::SPEC,
            Self::CloudsFog => &clouds_fog::SPEC,
            Self::Water => &water::SPEC,
            Self::MaterialDetail => &material_detail::SPEC,
            Self::VoxelRange => &voxel_range::SPEC,
            Self::VoxelReflection => &voxel_reflection::SPEC,
            Self::LampShadows => &lamp_shadows::SPEC,
            Self::IndirectLight => &indirect_light::SPEC,
            Self::HandLight => &hand_light::SPEC,
            Self::ActorShadows => &actor_shadows::SPEC,
        }
    }

    /// 存盘和对照用的名字。
    pub const fn key(self) -> &'static str {
        self.spec().key
    }

    /// 按名字找，认不出时为 `None`。
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.key() == key)
    }
}

/// 由低到高的预设。
const RISING: [Level; 6] = Level::ALL;
/// 高档起才有的预设。
const TRACED: [Level; 6] = [
    Level::Off,
    Level::Off,
    Level::Off,
    Level::High,
    Level::Top,
    Level::Cinema,
];
/// 最高档起开启的二值开关预设。
const TOP_ONLY: [Level; 6] = [
    Level::Off,
    Level::Off,
    Level::Off,
    Level::Off,
    Level::Top,
    Level::Top,
];
/// 仅第六档「影视」默认开启的预设（供 #7209–#7217 新效果使用）。
pub(super) const CINEMA_ONLY: [Level; 6] = [
    Level::Off,
    Level::Off,
    Level::Off,
    Level::Off,
    Level::Off,
    Level::Cinema,
];
