//! 单个分段选择，避免动态模糊和长曝光重复积分。
use crate::settings::picture::ShutterMode;

const MODES: [ShutterMode; 3] = [ShutterMode::Off, ShutterMode::Motion, ShutterMode::Long];
const LABELS: [&str; 3] = [
    "picture.shutter.off",
    "picture.shutter.motion",
    "picture.shutter.long",
];

pub(super) fn choices(mode: ShutterMode) -> (&'static [&'static str], usize) {
    (&LABELS, MODES.iter().position(|m| *m == mode).unwrap_or(0))
}

pub(super) fn mode(index: usize) -> ShutterMode {
    MODES.get(index).copied().unwrap_or_default()
}
