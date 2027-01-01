//! 画质单项、级别和五档预设表。植被与粒子沿用原有的独立设置，不归预设。

use super::super::ShaderTier;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 可单独调节的画质项。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityItem {
    /// 阴影。
    Shadows,
    /// 云和雾。
    CloudsFog,
    /// 水面与倒影。
    Water,
    /// 材质细节。
    MaterialDetail,
    /// 体素网格范围和远距遮挡。
    VoxelRange,
    /// 体素反射。
    VoxelReflection,
    /// 灯光遮挡。
    LampShadows,
    /// 间接光（全局光照）。
    IndirectLight,
    /// 手持光源。
    HandLight,
    /// 活物挡光。
    ActorShadows,
}

impl QualityItem {
    /// 设置页里的顺序。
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
}

/// 单项级别。开关类的项只分关和不关。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityLevel {
    /// 关。
    Off,
    /// 低。
    Low,
    /// 中。
    Medium,
    /// 高。
    High,
    /// 最高。
    Top,
    /// 影视。
    Cinema,
}

/// 单项覆盖，只记和预设不同的项。
pub type QualityOverrides = BTreeMap<QualityItem, QualityLevel>;

/// 预设 `tier` 里这一项的级别。
pub fn preset_level(tier: ShaderTier, item: QualityItem) -> QualityLevel {
    use QualityItem as I;
    use QualityLevel as L;
    let same = match tier {
        ShaderTier::Basic => L::Off,
        ShaderTier::Low => L::Low,
        ShaderTier::Medium => L::Medium,
        ShaderTier::High => L::High,
        ShaderTier::Top => L::Top,
        ShaderTier::Cinema => L::Cinema,
    };
    match item {
        I::Shadows | I::CloudsFog | I::Water | I::MaterialDetail => same,
        I::VoxelRange if same == L::Cinema => L::Cinema,
        I::VoxelReflection | I::LampShadows | I::IndirectLight if same >= L::High => same,
        I::HandLight | I::ActorShadows if same >= L::Top => L::Top,
        _ => L::Off,
    }
}
