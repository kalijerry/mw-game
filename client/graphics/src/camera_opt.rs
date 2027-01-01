//! 物理相机曝光与光学滤镜模型：M/P/A/S 曝光三角、6 种测光、直方图曝光、ND 与圆偏振镜。
//!
//! 本模块提供无 GPU 依赖的纯数学参考实现，与 `post.wgsl` 及 `voxel/shaders/frame.wgsl`
//! 中的公式一一对应，供渲染参数打包与单元测试共用。

mod exposure;
mod metering;
#[cfg(test)]
mod tests;

pub use exposure::{
    ev100_from_settings, solve_exposure, CameraExposure, ExposureMode, MeterMode, SolvedExposure,
    CAMERA_REF_EV, CPL_LOSS_STOPS, TARGET_MID_LUMA,
};
pub use metering::{cpl_reflect_factor, histogram_luma, meter_weight};
