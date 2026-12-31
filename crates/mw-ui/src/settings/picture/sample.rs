//! 画面页和桌面宿主开发用的纯数据样例：缺包、不可用项、部分档位和重名包。

use super::super::ShaderTier;
use super::{QualityItem, BUILTIN_PACK};

/// 某项用不了的原因，运行时给出，不存盘。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// 光影包没做这一项。
    PackLacks,
    /// 当前设备做不到。
    DeviceLacks,
    /// 游戏还没做好。
    NotReady,
}

/// 画面页列出一个包要知道的事。
#[derive(Clone, Debug, PartialEq)]
pub struct PackInfo {
    /// 稳定标识。
    pub key: &'static str,
    /// 显示名。
    pub name: &'static str,
    /// 现在能不能找到它。找不到仍保留玩家对它的选择。
    pub installed: bool,
    /// 提供的档位。
    pub tiers: &'static [ShaderTier],
    /// 用不了的项。
    pub unavailable: &'static [(QualityItem, Unavailable)],
}

/// 样例目录：自带包；两个同名不同标识的本地包（其一只有部分档位）；
/// 和自带包同名字不同来源的本地包；一个找不到的包。
pub const SAMPLE_PACKS: [PackInfo; 5] = [
    PackInfo {
        key: BUILTIN_PACK,
        name: "Standard",
        installed: true,
        tiers: &ShaderTier::ALL,
        unavailable: &[
            (QualityItem::HandLight, Unavailable::NotReady),
            (QualityItem::ActorShadows, Unavailable::NotReady),
        ],
    },
    PackInfo {
        key: "local:shore-a",
        name: "Shore",
        installed: true,
        tiers: &[ShaderTier::Low, ShaderTier::High],
        unavailable: &[
            (QualityItem::VoxelReflection, Unavailable::PackLacks),
            (QualityItem::IndirectLight, Unavailable::DeviceLacks),
        ],
    },
    PackInfo {
        key: "local:shore-b",
        name: "Shore",
        installed: true,
        tiers: &ShaderTier::ALL,
        unavailable: &[],
    },
    PackInfo {
        key: "local:standard",
        name: "Standard",
        installed: true,
        tiers: &[ShaderTier::Medium],
        unavailable: &[],
    },
    PackInfo {
        key: "local:gone",
        name: "Dusk",
        installed: false,
        tiers: &[],
        unavailable: &[],
    },
];
