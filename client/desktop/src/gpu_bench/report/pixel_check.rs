//! 开关遮挡剔除的画面差异，写进报告。

use serde_json::{json, Value};
use std::fmt::Write;

/// 一个机位上的差异，单位像素；只数通道差超过容差的。
pub(in crate::gpu_bench) struct PixelCheck {
    pub station: &'static str,
    /// 关与开之间不同的像素。
    pub changed: u64,
    /// 关着剔除连测两次之间不同的像素。
    pub noise: u64,
}

impl PixelCheck {
    pub(super) fn to_json(&self) -> Value {
        json!({"station": self.station, "changed": self.changed, "noise": self.noise})
    }
}

pub(super) fn markdown(out: &mut String, checks: &[PixelCheck]) {
    if checks.is_empty() {
        return;
    }
    out.push_str(
        "\n## 遮挡剔除画面核对\n\n\
         | 机位 | 关与开明显不同的像素 | 关着连测两次明显不同的像素 |\n| --- | --- | --- |\n",
    );
    for c in checks {
        let _ = writeln!(out, "| {} | {} | {} |", c.station, c.changed, c.noise);
    }
}
