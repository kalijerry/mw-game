//! 物理相机曝光三角（M/P/A/S）、ND 减光滤镜与圆偏振镜（C-PL）参数。

/// EV100 参考值：中灰亮度等于 [`TARGET_MID_LUMA`] 时对应 1.0 倍线性曝光增益。
pub const CAMERA_REF_EV: f32 = 10.0;
/// 测光目标中灰线性亮度（18% 反射率）。
pub const TARGET_MID_LUMA: f32 = 0.18;
/// 圆偏振镜开启时的固有透光损失（档）。
pub const CPL_LOSS_STOPS: f32 = 1.5;

/// 曝光模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExposureMode {
    /// 现有自动测光曲线（默认，保证最低到最高五档画面不变）。
    #[default]
    Auto,
    /// 手动曝光（M）：固定光圈、快门与 ISO（可选自动 ISO）。
    Manual,
    /// 程序自动（P）：按亮度自动匹配光圈与快门。
    Program,
    /// 光圈优先（A）：固定光圈，自动计算快门。
    Aperture,
    /// 快门优先（S）：固定快门，自动计算光圈。
    Shutter,
}

impl ExposureMode {
    /// 编码为着色器 uniform 浮点值。
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::Auto => 0.0,
            Self::Manual => 1.0,
            Self::Program => 2.0,
            Self::Aperture => 3.0,
            Self::Shutter => 4.0,
        }
    }
}

/// 测光区域模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeterMode {
    /// 评价测光（默认）：分区加权并抑制极端高光/阴影。
    #[default]
    Evaluative,
    /// 平均测光：整幅画面等权。
    Average,
    /// 中央重点测光。
    CenterWeighted,
    /// 局部测光：画面中心 18% 半径。
    Partial,
    /// 点测光：画面中心 6% 半径。
    Spot,
    /// 高光重点测光：向高光区域倾斜以保护亮部层次。
    HighlightWeighted,
}

impl MeterMode {
    /// 编码为着色器 uniform 整数下标。
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::Evaluative => 0,
            Self::Average => 1,
            Self::CenterWeighted => 2,
            Self::Partial => 3,
            Self::Spot => 4,
            Self::HighlightWeighted => 5,
        }
    }
}

/// 物理相机曝光与滤镜设置。默认值保持中性，不影响已有五档画面。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraExposure {
    /// 曝光模式。
    pub mode: ExposureMode,
    /// 光圈 f 值（1.0–32.0）。
    pub aperture: f32,
    /// 快门时间，秒（1/8000–30.0）。
    pub shutter: f32,
    /// 感光度 ISO（25–102400）。
    pub iso: f32,
    /// 是否启用自动 ISO。
    pub auto_iso: bool,
    /// 自动 ISO 上限（100–102400）。
    pub auto_iso_max: f32,
    /// 最低快门时间阈值，秒（1/4000–30.0）。
    pub min_shutter: f32,
    /// 测光模式。
    pub meter: MeterMode,
    /// 是否启用直方图截尾自动测光。
    pub histogram: bool,
    /// ND 减光滤镜档数（0–20，0 为关闭）。
    pub nd_stops: u8,
    /// 是否开启圆偏振镜（C-PL）。
    pub cpl_enabled: bool,
    /// 圆偏振镜旋转角度，度（0–180；90° 抑制偏振反光最强）。
    pub cpl_angle_deg: f32,
}

impl Default for CameraExposure {
    fn default() -> Self {
        Self {
            mode: ExposureMode::Auto,
            aperture: 4.0,
            shutter: 1.0 / 125.0,
            iso: 100.0,
            auto_iso: false,
            auto_iso_max: 6400.0,
            min_shutter: 1.0 / 60.0,
            meter: MeterMode::Evaluative,
            histogram: false,
            nd_stops: 0,
            cpl_enabled: false,
            cpl_angle_deg: 90.0,
        }
    }
}

impl CameraExposure {
    /// 是否处于完全中性状态（不改写现有五档默认测光与反光路径）。
    pub fn is_neutral(&self) -> bool {
        self.mode == ExposureMode::Auto
            && self.meter == MeterMode::Evaluative
            && !self.histogram
            && self.nd_stops == 0
            && !self.cpl_enabled
    }

    /// 滤镜合计减光档数（ND + C-PL）。
    pub fn filter_stops(&self) -> f32 {
        f32::from(self.nd_stops.min(20))
            + if self.cpl_enabled {
                CPL_LOSS_STOPS
            } else {
                0.0
            }
    }

    /// 编码到 `g.horizon.w` 的圆偏振镜参数：`0.0` 为关闭，`1.0..=2.0` 为 `1.0 + sin²(θ)`。
    pub fn cpl_uniform(&self) -> f32 {
        if !self.cpl_enabled {
            0.0
        } else {
            let s = self.cpl_angle_deg.clamp(0.0, 180.0).to_radians().sin();
            1.0 + s * s
        }
    }

    /// 编码测光模式、直方图开关与自动 ISO 开关到 `Look.meter_flags`。
    pub const fn meter_flags(&self) -> f32 {
        let base = self.meter.as_u32()
            + if self.histogram { 16 } else { 0 }
            + if self.auto_iso { 32 } else { 0 };
        base as f32
    }

    /// 收敛到合法物理范围，过滤 NaN / Inf。
    pub fn clamped(self) -> Self {
        let finite = |v: f32, lo: f32, hi: f32, or: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        let d = Self::default();
        Self {
            aperture: finite(self.aperture, 1.0, 32.0, d.aperture),
            shutter: finite(self.shutter, 1.0 / 8000.0, 30.0, d.shutter),
            iso: finite(self.iso, 25.0, 102400.0, d.iso),
            auto_iso_max: finite(self.auto_iso_max, 100.0, 102400.0, d.auto_iso_max),
            min_shutter: finite(self.min_shutter, 1.0 / 4000.0, 30.0, d.min_shutter),
            nd_stops: self.nd_stops.min(20),
            cpl_angle_deg: finite(self.cpl_angle_deg, 0.0, 180.0, d.cpl_angle_deg),
            ..self
        }
    }
}

/// 根据光圈 f 值、快门时间（秒）与 ISO 计算等效 EV100。
pub fn ev100_from_settings(aperture: f32, shutter: f32, iso: f32) -> f32 {
    ((aperture * aperture * 100.0) / (shutter * iso).max(1e-9)).log2()
}

/// 曝光三角求解结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolvedExposure {
    /// 最终光圈 f 值。
    pub aperture: f32,
    /// 最终快门时间（秒）。
    pub shutter: f32,
    /// 最终 ISO。
    pub iso: f32,
    /// 相机设定对应的 EV100。
    pub ev100: f32,
    /// 乘到线性场景亮度上的总曝光倍率（已含滤镜减光）。
    pub gain: f32,
}

/// 按物理曝光公式求解 M/P/A/S/Auto 模式下的光圈、快门、ISO 与最终线性增益。
pub fn solve_exposure(cam: CameraExposure, metered_luma: f32, ev_comp: f32) -> SolvedExposure {
    let cam = cam.clamped();
    let f_stops = cam.filter_stops();
    let ev_scene = CAMERA_REF_EV + (metered_luma.max(1e-5) / TARGET_MID_LUMA).log2() - ev_comp;
    let ev_target = ev_scene - f_stops;
    let ev_pow = ev_target.exp2();
    let solve_iso =
        |n: f32, t: f32| ((n * n * 100.0) / (t * ev_pow).max(1e-9)).clamp(25.0, cam.auto_iso_max);
    let (mut n, mut t, mut iso) = (cam.aperture, cam.shutter, cam.iso);
    match cam.mode {
        ExposureMode::Auto => {
            let gain = (TARGET_MID_LUMA / metered_luma.max(1e-5)) * (ev_comp - f_stops).exp2();
            return SolvedExposure {
                aperture: n,
                shutter: t,
                iso,
                ev100: ev_target,
                gain,
            };
        }
        ExposureMode::Program => {
            n = ((ev_target - 6.0) * 0.25).exp2().clamp(1.4, 16.0);
            iso = 100.0_f32.clamp(25.0, cam.auto_iso_max);
            t = (n * n * 100.0) / (iso * ev_pow).max(1e-9);
            if t > cam.min_shutter {
                t = cam.min_shutter;
                iso = solve_iso(n, t);
            } else {
                t = t.clamp(1.0 / 8000.0, 30.0);
            }
        }
        ExposureMode::Aperture => {
            iso = if cam.auto_iso {
                100.0_f32.min(cam.auto_iso_max)
            } else {
                cam.iso
            };
            t = (n * n * 100.0) / (iso * ev_pow).max(1e-9);
            if cam.auto_iso && t > cam.min_shutter {
                t = cam.min_shutter;
                iso = solve_iso(n, t);
            } else {
                t = t.clamp(1.0 / 8000.0, 30.0);
            }
        }
        ExposureMode::Shutter => {
            iso = if cam.auto_iso {
                100.0_f32.min(cam.auto_iso_max)
            } else {
                cam.iso
            };
            let n_raw = (ev_pow * t * iso / 100.0).max(1e-6).sqrt();
            n = n_raw.clamp(1.0, 32.0);
            if cam.auto_iso && !(1.0..=32.0).contains(&n_raw) {
                iso = solve_iso(n, t);
            }
        }
        ExposureMode::Manual => {
            if cam.auto_iso {
                iso = solve_iso(n, t);
            }
        }
    }
    let ev100 = ev100_from_settings(n, t, iso);
    let gain = (CAMERA_REF_EV - ev100 - f_stops).exp2();
    SolvedExposure {
        aperture: n,
        shutter: t,
        iso,
        ev100,
        gain,
    }
}
