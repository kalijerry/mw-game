//! 光学镜组拓扑、镀膜、鱼眼投影与重建模式枚举（从 `lenses.rs` 拆出以控制单文件规模）。

/// 15 种原创命名的自定义光学镜组拓扑。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpticalDesign {
    /// 现代非球面定焦（高解析低畸变）。
    #[default]
    AsphericPrime,
    /// 对称双高斯（柔美涡旋散景）。
    SymmetricDouble,
    /// 复古七片暖调（温和反差与暖色镀膜）。
    VintageSeven,
    /// 弧面场曲肖像（边缘旋焦与明显场曲）。
    CurvedPortrait,
    /// 三片式高反差（通透硬朗）。
    TripletContrast,
    /// 四片紧凑型（锐利便携）。
    FourElementCompact,
    /// 柱面变形宽银幕（横向压缩感）。
    AnamorphicCylindrical,
    /// 反望远广角（经典人文透视）。
    RetroWide,
    /// 直线超广角（严格控制直线弯曲）。
    RectilinearUltraWide,
    /// 波浪畸变超广角（中段桶形转边缘枕形）。
    MustacheWide,
    /// 等距投影鱼眼。
    EquidistantFisheye,
    /// 正射投影鱼眼（中心放大更强）。
    OrthographicFisheye,
    /// 切趾柔焦人像（平滑光斑边缘）。
    ApodizedTele,
    /// 球差可控柔焦（高光微雾）。
    SoftFocusSpherical,
    /// 超大口径夜拍（强暗角与柔光边）。
    UltraFastAspheric,
}

impl OpticalDesign {
    /// 全部 15 种镜组拓扑，固定下标 `0..=14`。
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

    /// 由固定下标 `0..=14` 解析。
    pub const fn from_index(idx: u8) -> Self {
        let i = if idx as usize >= Self::ALL.len() {
            0
        } else {
            idx as usize
        };
        Self::ALL[i]
    }
}

/// 镜片镀膜特性。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LensCoating {
    /// 无镀膜（高眩光、低反差）。
    Uncoated,
    /// 单层暖调镀膜。
    SingleWarm,
    /// 多层中性镀膜。
    #[default]
    MultiNeutral,
    /// 电影青蓝镀膜。
    CinemaCyan,
    /// 萤石低色散镀膜。
    FluoriteLowCa,
}

/// 鱼眼投影模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FisheyeKind {
    /// 普通直线/径向畸变投影。
    #[default]
    None,
    /// 等距鱼眼投影（`r ∝ θ`）。
    Equidistant,
    /// 正射鱼眼投影（`r ∝ sin θ`）。
    Orthographic,
}

impl FisheyeKind {
    /// 着色器 uniform 数值编码。
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Equidistant => 1.0,
            Self::Orthographic => 2.0,
        }
    }
}

/// 鱼眼裁切方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FisheyeCrop {
    /// 填满四角（不留黑边）。
    #[default]
    FillCorners,
    /// 匹配横宽（保留更完整像场，极端投影四角可呈黑边）。
    MatchWidth,
}

/// 畸变/鱼眼后的重建方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WarpRecon {
    /// 自动：静止时使用 TAA 抖动重建，移动时使用最终拉伸。
    #[default]
    Auto,
    /// 最终拉伸（单帧直接重采样）。
    FinalStretch,
    /// TAA 抖动重建（静止多帧累积锐利中心细节）。
    TaaJitter,
}
