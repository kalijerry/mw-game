//! 体素局的启动参数。

use mw_stream::{LodRing, StreamConfig};

/// 流式加载范围：近处细网格，远处按距离合并成粗网格，视距比细网格单独能撑的更远。
pub(super) fn far_view() -> StreamConfig {
    StreamConfig {
        radius_h: 14,
        lod: vec![LodRing { from: 7, step: 2 }, LodRing { from: 10, step: 4 }],
        ..StreamConfig::default()
    }
}

/// 种子：环境变量 `MW_SEED`，否则固定值，方便复现。
pub(super) fn seed() -> i64 {
    std::env::var("MW_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2026)
}
