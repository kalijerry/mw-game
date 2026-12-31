//! 全局镜头偏好，和光影包、画质预设分开。默认值是中性的。
//!
//! 光晕和景深的开关沿用 [`Settings::glow`] 与 [`Settings::depth_blur`]，
//! 这里只记强度和样式，旧配置不用换算。

use super::super::Settings;
use super::QualityLevel;
use serde::{Deserialize, Serialize};

/// 景深虚哪些东西。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepthMode {
    /// 关。
    Off,
    /// 只虚背景。
    #[default]
    Background,
    /// 拍照用，前后都虚。
    Photo,
}

/// 镜头风格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LensStyle {
    /// 清晰：全部中性。
    Clear,
    /// 柔光。
    Soft,
    /// 电影。
    Cinematic,
    /// 自定义：和上面几种都不一样。
    Custom,
}

/// 按强度调的镜头项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LensItem {
    /// 眩光。
    Flare,
    /// 鬼影。
    Ghosts,
    /// 亮点光斑。
    LightSpots,
    /// 星芒。
    Starburst,
    /// 光环。
    Halo,
    /// 镜头污渍。
    Dirt,
    /// 雾化眩光。
    HazeGlare,
    /// 点扩散。
    PointSpread,
}

/// 存盘的镜头偏好。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LensPrefs {
    /// 曝光补偿，档，加 1 亮一倍。
    pub exposure_compensation: f32,
    /// 光晕开着时的强度，1 是原有强度。
    pub glow_strength: f32,
    /// 景深开着时的样式。
    pub depth_of_field: DepthMode,
    /// 对焦距离，格。`None` 是对准画面中间。
    pub focus_distance: Option<f32>,
    /// 虚化量，1 是原有强度。
    pub blur_amount: f32,
    /// 暗角。
    pub vignette: f32,
    /// 眩光。
    pub flare: f32,
    /// 鬼影。
    pub ghosts: f32,
    /// 亮点光斑。
    pub light_spots: f32,
    /// 星芒。
    pub starburst: f32,
    /// 光环。
    pub halo: f32,
    /// 镜头污渍。
    pub dirt: f32,
    /// 雾化眩光。
    pub haze_glare: f32,
    /// 点扩散。
    pub point_spread: f32,
    /// 镜头质量，只改采样成本。
    pub lens_quality: QualityLevel,
}

impl Default for LensPrefs {
    fn default() -> Self {
        Self {
            exposure_compensation: 0.0,
            glow_strength: 1.0,
            depth_of_field: DepthMode::Background,
            focus_distance: None,
            blur_amount: 1.0,
            vignette: 0.0,
            flare: 0.0,
            ghosts: 0.0,
            light_spots: 0.0,
            starburst: 0.0,
            halo: 0.0,
            dirt: 0.0,
            haze_glare: 0.0,
            point_spread: 0.0,
            lens_quality: QualityLevel::Top,
        }
    }
}

impl LensPrefs {
    /// 按项取强度的位置。
    pub fn strength_mut(&mut self, item: LensItem) -> &mut f32 {
        match item {
            LensItem::Flare => &mut self.flare,
            LensItem::Ghosts => &mut self.ghosts,
            LensItem::LightSpots => &mut self.light_spots,
            LensItem::Starburst => &mut self.starburst,
            LensItem::Halo => &mut self.halo,
            LensItem::Dirt => &mut self.dirt,
            LensItem::HazeGlare => &mut self.haze_glare,
            LensItem::PointSpread => &mut self.point_spread,
        }
    }

    pub(in super::super) fn clamp(&mut self) {
        let finite = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        self.exposure_compensation = finite(self.exposure_compensation, -3.0, 3.0, 0.0);
        self.glow_strength = finite(self.glow_strength, 0.0, 2.0, 1.0);
        self.blur_amount = finite(self.blur_amount, 0.0, 2.0, 1.0);
        self.vignette = finite(self.vignette, 0.0, 1.0, 0.0);
        self.focus_distance = self
            .focus_distance
            .filter(|d| d.is_finite())
            .map(|d| d.clamp(0.5, 512.0));
        for item in [
            LensItem::Flare,
            LensItem::Ghosts,
            LensItem::LightSpots,
            LensItem::Starburst,
            LensItem::Halo,
            LensItem::Dirt,
            LensItem::HazeGlare,
            LensItem::PointSpread,
        ] {
            let v = self.strength_mut(item);
            *v = finite(*v, 0.0, 1.0, 0.0);
        }
    }
}

/// 这一刻交给渲染端的镜头值，已按开关和防晕模式处理过。
#[derive(Clone, Debug, PartialEq)]
pub struct ShownLens {
    /// 光晕强度，0 是关。
    pub glow_strength: f32,
    /// 景深样式。
    pub depth_of_field: DepthMode,
    /// 其余各项。其中 `glow_strength` 和 `depth_of_field` 是记着的样式，以上面两项为准。
    pub prefs: LensPrefs,
}

impl Settings {
    /// 设光晕强度，0 就是关掉。不影响测光。
    pub fn set_glow_strength(&mut self, strength: f32) {
        self.glow = strength > 0.0;
        if self.glow {
            self.lens.glow_strength = strength;
            self.lens.clamp();
        }
    }

    /// 设景深。
    pub fn set_depth_mode(&mut self, mode: DepthMode) {
        self.depth_blur = mode != DepthMode::Off;
        if self.depth_blur {
            self.lens.depth_of_field = mode;
        }
    }

    /// 要渲染的镜头值。防晕模式临时去掉景深和各种眩光，存着的选择不变。
    pub fn shown_lens(&self) -> ShownLens {
        let mut prefs = self.lens.clone();
        if self.accessibility.comfort {
            let neutral = LensPrefs::default();
            prefs = LensPrefs {
                exposure_compensation: prefs.exposure_compensation,
                glow_strength: prefs.glow_strength,
                vignette: prefs.vignette,
                lens_quality: prefs.lens_quality,
                ..neutral
            };
        }
        ShownLens {
            glow_strength: if self.glow { prefs.glow_strength } else { 0.0 },
            depth_of_field: if self.shows_depth_blur() {
                prefs.depth_of_field
            } else {
                DepthMode::Off
            },
            prefs,
        }
    }

    /// 存着的镜头选择算哪种风格。镜头质量不算。
    pub fn lens_style(&self) -> LensStyle {
        let own = self.picture_snapshot();
        [LensStyle::Clear, LensStyle::Soft, LensStyle::Cinematic]
            .into_iter()
            .find(|style| {
                let mut other = self.clone();
                other.set_lens_style(*style);
                // 关着的光晕和景深记的样式不参与比较。
                if !other.glow {
                    other.lens.glow_strength = own.lens.glow_strength;
                }
                if !other.depth_blur {
                    other.lens.depth_of_field = own.lens.depth_of_field;
                }
                other.picture_snapshot() == own
            })
            .unwrap_or(LensStyle::Custom)
    }

    /// 套用一种风格；`Custom` 不改任何值。镜头质量和画质不动。
    pub fn set_lens_style(&mut self, style: LensStyle) {
        let (glow, vignette, flare, ghosts) = match style {
            LensStyle::Clear => (0.0, 0.0, 0.0, 0.0),
            LensStyle::Soft => (0.6, 0.2, 0.0, 0.0),
            LensStyle::Cinematic => (1.0, 0.35, 0.5, 0.3),
            LensStyle::Custom => return,
        };
        self.lens = LensPrefs {
            vignette,
            flare,
            ghosts,
            lens_quality: self.lens.lens_quality,
            glow_strength: self.lens.glow_strength,
            depth_of_field: self.lens.depth_of_field,
            ..LensPrefs::default()
        };
        self.set_glow_strength(glow);
        self.set_depth_mode(DepthMode::Off);
    }
}
