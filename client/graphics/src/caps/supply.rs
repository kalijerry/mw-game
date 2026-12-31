//! 光影包给什么、设备缺什么。
use super::{tier_index, Channel, Channels, Item, Level, Ready};
use crate::voxel::pack::{Caps, ShaderPack, Tier};

/// 光影包走哪条画法。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// 基础画面。
    Basic,
    /// 轻量画法：一遍画完材质与光照，不写几何贴图。
    Lite,
    /// 分层画法：先写几何贴图，再逐像素打光。
    Layered,
    /// 游戏以外的包，能力以声明为准。
    External,
}

/// 一个光影包实际提供的东西。
#[derive(Clone, Debug, PartialEq)]
pub struct PackSupply {
    /// 来源，只用来显示，不参与判断。
    pub name: String,
    /// 画法。
    pub path: Path,
    /// 提供的通道。
    pub channels: Channels,
    /// 每项给到哪一级，以及能不能单独调。
    items: [(Level, bool); Item::ALL.len()],
}

impl PackSupply {
    /// 一个着色器包提供什么。
    pub fn of(pack: &ShaderPack) -> Self {
        Self::from_caps(&pack.origin, pack.caps(), pack.tier)
    }

    /// 按渲染器给这个包开的功能算，不看来源；`tier` 只用来查预设值和阴影图尺寸。
    pub fn from_caps(name: &str, caps: Caps, tier: Tier) -> Self {
        let mut made = if caps.deferred {
            Self::built_in(Path::Layered, tier)
        } else if caps.lite {
            Self::built_in(Path::Lite, tier)
        } else if tier == Tier::Baseline {
            Self::built_in(Path::Basic, tier)
        } else {
            // 资源目录里的着色器没有声明，只有阴影图是渲染器替它画的。
            let mut made = Self::external("", Channels::of(&[Channel::SunShadow]), &[]);
            let level = Item::Shadows.spec().preset[tier_index(tier)];
            made.items[Item::Shadows as usize] = (level, false);
            made
        };
        made.name = name.into();
        made
    }

    /// 自带的画法在某一档提供什么。
    pub fn built_in(path: Path, tier: Tier) -> Self {
        let channels = match path {
            Path::Basic | Path::External => Channels::NONE,
            Path::Lite => Channels::of(&[Channel::LinearColor, Channel::Depth, Channel::SunShadow]),
            Path::Layered => Channels::ALL,
        };
        let items = Item::ALL.map(|item| {
            let spec = item.spec();
            let level = match (spec.ready, path) {
                (Ready::Planned, _) | (_, Path::Basic | Path::External) => Level::Off,
                (Ready::WithTier, _) => spec.preset[tier_index(tier)],
                (Ready::Alone, Path::Lite) => spec.lite,
                (Ready::Alone, Path::Layered) if spec.switch => Level::Top,
                (Ready::Alone, Path::Layered) => Level::Cinema,
            };
            let able = channels.lacks(spec.needs).is_none();
            let level = if able { level } else { Level::Off };
            (level, spec.ready == Ready::Alone)
        });
        Self {
            name: String::new(),
            path,
            channels,
            items,
        }
    }

    /// 游戏以外的包，按它声明的通道和每项最高级。声明不等于可用，见 [`Self::problems`]。
    pub fn external(name: &str, channels: Channels, most: &[(Item, Level)]) -> Self {
        let mut items = [(Level::Off, false); Item::ALL.len()];
        for (item, level) in most {
            items[*item as usize] = (*level, true);
        }
        Self {
            name: name.into(),
            path: Path::External,
            channels,
            items,
        }
    }

    /// 这一项最高给到哪一级；不能单独调时就是固定的那一级。
    pub fn level(&self, item: Item) -> Level {
        self.items[item as usize].0
    }

    /// 这一项能不能单独调。
    pub fn alone(&self, item: Item) -> bool {
        self.items[item as usize].1
    }

    /// 声明里自相矛盾的地方，每条一句给人看的话。没有问题时为空。
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.channels.has(Channel::Geometry) && !self.channels.has(Channel::Depth) {
            found.push("声明了几何贴图，却没有场景深度".into());
        }
        for item in Item::ALL.into_iter().filter(|i| self.level(*i).on()) {
            if let Some(channel) = self.channels.lacks(item.spec().needs) {
                let (key, missing) = (item.key(), channel.name());
                found.push(format!("声明了 {key}，却没有{missing}"));
            }
        }
        found
    }
}

/// 当前设备能用的通道。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceSupply {
    /// 能用的通道。
    pub channels: Channels,
    /// 有通道用不了时，显卡或驱动给的原话。
    pub why: Option<String>,
}

impl DeviceSupply {
    /// 什么都能用。
    pub const FULL: Self = Self {
        channels: Channels::ALL,
        why: None,
    };
}
