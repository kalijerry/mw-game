//! 镜头：场景画完之后、界面之前的处理。和画质预设互不影响，默认值不改变现有画面。
//!
//! 每步读什么、写什么：
//!
//! | 步骤 | 读 | 给出 |
//! | --- | --- | --- |
//! | 测光 | 线性颜色 | 1×1 的曝光倍率。只读场景，不读后面任何一步的结果 |
//! | 景深 | 线性颜色、深度 | 线性颜色 |
//! | [`Slot::Visibility`] | 深度、日月投影 | 日月各露出几成 |
//! | [`Slot::Highlights`] | 线性颜色 | 场景里的亮点 |
//! | [`Slot::Optics`] | 前两步的结果、曝光 | 要叠加的线性光，黑色是没有 |
//! | 合成 | 以上全部 | 光晕、叠加、曝光、色调映射和暗角，只做这一次 |
//!
//! 测光、景深和合成是后处理自己的步骤。三个 [`Slot`] 各装各的，没装或缺输入就跳过。
//! 没有线性颜色说明画面已经做过色调映射，曝光和光晕这类就不再处理。
mod basic;
mod bokeh;
mod inputs;
mod report;
mod slots;

pub use crate::optics::Optics;
pub use crate::post::analog::TapeSettings;
pub use crate::post::grade::GradeSettings;
pub use crate::post::look::{
    CubeLut, CubeLutError, HdrMode, LookParams, LookPreset, LookPresetId, LookSettings,
    MAX_LUT_BYTES, MAX_LUT_DIM, PRESETS as LOOK_PRESETS,
};
pub use basic::{Basic, Metering, SPECS};
pub use bokeh::Bokeh;
pub use inputs::{LensGpu, LensInputs, SkySource};
pub use report::{lens_report, LensReport, LensSpec};
pub use slots::{LensOutput, LensPass, LensRack, Slot};

use crate::caps::Level;

/// 光照积分方式。两种曝光都使用相机面板指定的快门时间。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shutter {
    #[default]
    Off,
    Motion,
    Long,
}

/// 全部镜头设置。默认值是中性的。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensSettings {
    pub shutter: Shutter,
    /// 曝光、光晕、景深和暗角。
    pub basic: Basic,
    /// 眩光、鬼影和光斑这组。
    pub optics: Optics,
    /// 18 档原创光学镜头预设、15 种自定义镜组与畸变/鱼眼/TAA 重建。
    pub optical: crate::optics::OpticalLens,
    /// 光圈形状与离焦透射率，光学镜头开启时生效。
    pub bokeh: Bokeh,
    /// 独立画面风格（Look）、浦肯野暗视偏移、雾化泛光、HDR/CAS/颗粒与 LUT 强度。
    pub look: LookSettings,
    /// 镜头质量，只改采样成本，不改强度。
    pub quality: Level,
}

impl Default for LensSettings {
    fn default() -> Self {
        Self {
            shutter: Shutter::Off,
            basic: Basic::default(),
            optics: Optics::default(),
            optical: crate::optics::OpticalLens::default(),
            bokeh: Bokeh::default(),
            look: LookSettings::default(),
            quality: Level::Top,
        }
    }
}
