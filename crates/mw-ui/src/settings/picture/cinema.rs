//! 决策 0019 的四轴正交设置契约与扩展登记点。
//!
//! 后续子单（#7202–#7217）在此目录新增各自主题文件（例如 `camera.rs`、`look.rs`、
//! `grade.rs`、`analog.rs`），并在 `settings/picture.rs` 按名称排序登记，
//! 默认值必须为中性或关闭，确保最低到最高五档默认画面逐像素不变。

use serde::{Deserialize, Serialize};

/// 画面设置的四条正交控制轴（参见 ADR 0019）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureAxis {
    /// 轴 1：光影包（按稳定标识独立寄存画质设置）。
    Pack,
    /// 轴 2：六档画质预设与逐项覆盖。
    Quality,
    /// 轴 3：画面风格、3D LUT、7 段调色与复古滤镜（默认中性或关闭）。
    LookGrade,
    /// 轴 4：物理相机、光学镜头、景深与畸变（默认中性或关闭）。
    CameraLens,
}

impl PictureAxis {
    /// 四条控制轴的固定顺序。
    pub const ALL: [Self; 4] = [Self::Pack, Self::Quality, Self::LookGrade, Self::CameraLens];

    /// 语言表里的标签键。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Pack => "picture.axis.pack",
            Self::Quality => "picture.axis.quality",
            Self::LookGrade => "picture.axis.look_grade",
            Self::CameraLens => "picture.axis.camera_lens",
        }
    }
}
