//! 18 档原创光学镜头预设、15 种自定义镜组拓扑、畸变/鱼眼数学与 TAA 抖动工具。

pub mod presets;
#[cfg(test)]
mod tests;
pub mod types;
pub mod warp_math;

pub use presets::{preset_by_id, PRESETS};
pub use types::{FisheyeCrop, FisheyeKind, LensCoating, OpticalDesign, WarpRecon};
pub use warp_math::{halton_jitter, radial_fit_scale, warp_uv};

/// 取 15 种自定义镜组拓扑各自的代表默认模板。
pub fn design_defaults(design: OpticalDesign) -> LensPreset {
    use OpticalDesign as D;
    let id = match design {
        D::AsphericPrime => 1,
        D::FourElementCompact => 2,
        D::SymmetricDouble => 3,
        D::VintageSeven => 4,
        D::CurvedPortrait => 5,
        D::AnamorphicCylindrical => 6,
        D::TripletContrast => 8,
        D::RetroWide => 9,
        D::RectilinearUltraWide => 11,
        D::MustacheWide => 12,
        D::EquidistantFisheye => 13,
        D::OrthographicFisheye => 14,
        D::ApodizedTele => 15,
        D::SoftFocusSpherical => 16,
        D::UltraFastAspheric => 17,
    };
    *preset_by_id(id)
}

/// 单档光学镜头预设参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensPreset {
    /// 固定预设编号（0 为自定义模板，1–18 为 18 档原创预设）。
    pub id: u8,
    /// 稳定代号。
    pub code: &'static str,
    /// 镜组拓扑。
    pub design: OpticalDesign,
    /// 镀膜类型。
    pub coating: LensCoating,
    /// 等效焦距，毫米。
    pub focal_mm: f32,
    /// 最大光圈 f 值。
    pub max_aperture: f32,
    /// 光圈叶片数。
    pub blades: u8,
    /// 径向畸变一阶系数（负值为桶形，正值为枕形）。
    pub distortion_k1: f32,
    /// 径向畸变二阶系数（与 k1 反向可形成波浪畸变）。
    pub distortion_k2: f32,
    /// 径向畸变三阶系数。
    pub mustache_k3: f32,
    /// 倍率色散强度。
    pub lateral_ca: f32,
    /// 鱼眼投影类型。
    pub fisheye: FisheyeKind,
    /// 横向变形压缩比。
    pub squeeze_x: f32,
    /// 涡旋散景系数。
    pub swirl: f32,
    /// 切趾平滑系数。
    pub apodization: f32,
    /// 柔焦球差强度。
    pub soft_focus: f32,
    /// 猫眼口径蚀系数。
    pub cat_eye: f32,
    /// 镀膜色调系数。
    pub tint: [f32; 3],
}

/// 渲染器持有的光学镜头配置。默认关闭，零额外通道耗时。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpticalLens {
    /// 总开关。
    pub enabled: bool,
    /// 预设编号：`0` 自定义，`1..=18` 固定预设。
    pub preset_id: u8,
    /// 自定义模式下的镜组拓扑。
    pub design: OpticalDesign,
    /// 自定义模式下的镀膜。
    pub coating: LensCoating,
    /// 光圈叶片数（5–15）。
    pub blades: u8,
    /// 畸变强度倍率（0.0–2.0）。
    pub distortion_strength: f32,
    /// 自定义一阶畸变系数（-0.6–0.6）。
    pub distortion_k1: f32,
    /// 自定义二阶畸变系数（-0.4–0.4）。
    pub distortion_k2: f32,
    /// 自定义三阶波浪畸变系数（-0.2–0.2）。
    pub mustache_k3: f32,
    /// 自定义倍率色散（0.0–0.02）。
    pub lateral_ca: f32,
    /// 自定义鱼眼投影。
    pub fisheye: FisheyeKind,
    /// 鱼眼裁切方式。
    pub fisheye_crop: FisheyeCrop,
    /// 畸变重采样重建方式。
    pub recon: WarpRecon,
}

impl Default for OpticalLens {
    fn default() -> Self {
        Self {
            enabled: false,
            preset_id: 1,
            design: OpticalDesign::AsphericPrime,
            coating: LensCoating::MultiNeutral,
            blades: 9,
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

/// 解析预设与倍率后的有效光学参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedLens {
    pub k1: f32,
    pub k2: f32,
    pub k3: f32,
    pub lateral_ca: f32,
    pub fisheye: FisheyeKind,
    pub soft_focus: f32,
    pub swirl: f32,
    pub apodization: f32,
    pub cat_eye: f32,
    pub squeeze_x: f32,
    pub blades: u8,
    pub coating: LensCoating,
    pub tint: [f32; 3],
}

impl OpticalLens {
    /// 收敛所有数值参数并保证有限。
    pub fn clamped(self) -> Self {
        let f = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        Self {
            preset_id: self.preset_id.min(18),
            blades: self.blades.clamp(5, 15),
            distortion_strength: f(self.distortion_strength, 0.0, 2.0, 1.0),
            distortion_k1: f(self.distortion_k1, -0.6, 0.6, 0.0),
            distortion_k2: f(self.distortion_k2, -0.4, 0.4, 0.0),
            mustache_k3: f(self.mustache_k3, -0.2, 0.2, 0.0),
            lateral_ca: f(self.lateral_ca, 0.0, 0.02, 0.0),
            ..self
        }
    }

    /// 合并预设编号、自定义参数与畸变倍率，得到最终生效参数。
    pub fn resolved(&self) -> ResolvedLens {
        let s = self.clamped();
        let base = if s.preset_id == 0 {
            let mut p = design_defaults(s.design);
            p.coating = s.coating;
            p.blades = s.blades;
            p.distortion_k1 = s.distortion_k1;
            p.distortion_k2 = s.distortion_k2;
            p.mustache_k3 = s.mustache_k3;
            p.lateral_ca = s.lateral_ca;
            p.fisheye = s.fisheye;
            p
        } else {
            *preset_by_id(s.preset_id)
        };
        let scale = s.distortion_strength;
        ResolvedLens {
            k1: (base.distortion_k1 * scale).clamp(-0.6, 0.6),
            k2: (base.distortion_k2 * scale).clamp(-0.4, 0.4),
            k3: (base.mustache_k3 * scale).clamp(-0.2, 0.2),
            lateral_ca: base.lateral_ca,
            fisheye: base.fisheye,
            soft_focus: base.soft_focus,
            swirl: base.swirl,
            apodization: base.apodization,
            cat_eye: base.cat_eye,
            squeeze_x: base.squeeze_x,
            blades: base.blades,
            coating: base.coating,
            tint: base.tint,
        }
    }

    /// 是否需要运行畸变/鱼眼/色散/柔焦重采样通道。关闭时返回 `false`，零额外耗时。
    pub fn warp_active(&self) -> bool {
        if !self.enabled {
            return false;
        }
        let r = self.resolved();
        r.fisheye != FisheyeKind::None
            || r.k1.abs() + r.k2.abs() + r.k3.abs() > 1e-4
            || r.lateral_ca > 1e-4
            || r.soft_focus > 1e-4
    }
}
