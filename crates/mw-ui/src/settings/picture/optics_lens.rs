//! 光学镜头预设（0 号自定义 + 1–18 号原创预设）、15 种镜组拓扑与畸变/鱼眼/TAA 设置数据。
//!
//! 与 [`super::LensPrefs`]（清晰/柔光/电影/自定义快捷风格，保持 `lens.rs` 精简不动）及画质预设正交。

use super::super::Settings;
use serde::{Deserialize, Serialize};

/// 15 种自定义光学镜组拓扑（固定下标 0–14）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpticalDesign {
    #[default]
    AsphericPrime,
    SymmetricDouble,
    VintageSeven,
    CurvedPortrait,
    TripletContrast,
    FourElementCompact,
    AnamorphicCylindrical,
    RetroWide,
    RectilinearUltraWide,
    MustacheWide,
    EquidistantFisheye,
    OrthographicFisheye,
    ApodizedTele,
    SoftFocusSpherical,
    UltraFastAspheric,
}

impl OpticalDesign {
    /// 全部 15 种镜组拓扑。
    pub const ALL: [Self; 15] = [
        Self::AsphericPrime,
        Self::SymmetricDouble,
        Self::VintageSeven,
        Self::CurvedPortrait,
        Self::TripletContrast,
        Self::FourElementCompact,
        Self::AnamorphicCylindrical,
        Self::RetroWide,
        Self::RectilinearUltraWide,
        Self::MustacheWide,
        Self::EquidistantFisheye,
        Self::OrthographicFisheye,
        Self::ApodizedTele,
        Self::SoftFocusSpherical,
        Self::UltraFastAspheric,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|item| *item == self).unwrap_or(0)
    }

    pub fn from_index(idx: usize) -> Self {
        Self::ALL.get(idx).copied().unwrap_or(Self::AsphericPrime)
    }
}

/// 镜片镀膜类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LensCoating {
    Uncoated,
    SingleWarm,
    #[default]
    MultiNeutral,
    CinemaCyan,
    FluoriteLowCa,
}

/// 鱼眼投影类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FisheyeKind {
    #[default]
    None,
    Equidistant,
    Orthographic,
}

/// 鱼眼裁切方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FisheyeCrop {
    #[default]
    FillCorners,
    MatchWidth,
}

/// 畸变/鱼眼后的重建方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarpRecon {
    #[default]
    Auto,
    FinalStretch,
    TaaJitter,
}

/// 存盘的光学镜头配置。默认关闭，不影响五档默认画面且零额外通道耗时。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpticalLensPrefs {
    pub enabled: bool,
    pub preset_id: u8,
    pub design: OpticalDesign,
    pub coating: LensCoating,
    pub blades: u8,
    pub roundness: f32,
    pub rim: f32,
    pub axial: f32,
    pub distortion_strength: f32,
    pub distortion_k1: f32,
    pub distortion_k2: f32,
    pub mustache_k3: f32,
    pub lateral_ca: f32,
    pub fisheye: FisheyeKind,
    pub fisheye_crop: FisheyeCrop,
    pub recon: WarpRecon,
}

impl Default for OpticalLensPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            preset_id: 1,
            design: OpticalDesign::AsphericPrime,
            coating: LensCoating::MultiNeutral,
            blades: 9,
            roundness: 0.25,
            rim: 0.,
            axial: 0.,
            distortion_strength: 1.0,
            distortion_k1: 0.0,
            distortion_k2: 0.0,
            mustache_k3: 0.0,
            lateral_ca: 0.0,
            fisheye: FisheyeKind::None,
            fisheye_crop: FisheyeCrop::FillCorners,
            recon: WarpRecon::Auto,
        }
    }
}

impl OpticalLensPrefs {
    /// 是否处于默认关闭中性态。
    pub fn is_neutral(&self) -> bool {
        !self.enabled
    }

    pub(in super::super) fn clamp(&mut self) {
        let finite = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        self.preset_id = self.preset_id.min(18);
        self.roundness = finite(self.roundness, 0., 1., 0.25);
        self.rim = finite(self.rim, -1., 1., 0.);
        self.axial = finite(self.axial, 0., 1., 0.);
        self.blades = self.blades.clamp(5, 15);
        self.distortion_strength = finite(self.distortion_strength, 0.0, 2.0, 1.0);
        self.distortion_k1 = finite(self.distortion_k1, -0.6, 0.6, 0.0);
        self.distortion_k2 = finite(self.distortion_k2, -0.4, 0.4, 0.0);
        self.mustache_k3 = finite(self.mustache_k3, -0.2, 0.2, 0.0);
        self.lateral_ca = finite(self.lateral_ca, 0.0, 0.02, 0.0);
    }
}

impl Settings {
    /// 交给渲染器的光学镜头配置。防晕模式临时关闭强畸变与鱼眼，不改存盘值。
    pub fn shown_optics(&self) -> OpticalLensPrefs {
        let mut shown = self.optics.clone();
        if self.accessibility.comfort {
            shown.enabled = false;
            shown.fisheye = FisheyeKind::None;
            shown.distortion_strength = 0.0;
        }
        shown
    }
}
