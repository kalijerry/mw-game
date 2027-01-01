//! 物理材质页的透明体分节，与雨面共用撤销快照。
use super::picture_materials::MaterialKnob as K;
use crate::settings::{Settings, ShaderTier};

pub(super) const MODES: [&str; 4] = [
    "picture.materials.follow",
    "picture.materials.off",
    "picture.glass.simple",
    "picture.glass.full",
];

pub(super) fn lock(k: K, s: &Settings) -> Option<&'static str> {
    if !matches!(k, K::Reflection | K::GlassFocus | K::IceFocus) {
        return None;
    }
    let enabled = s
        .materials
        .glass_mode
        .map_or(s.shaders == ShaderTier::Cinema, |n| n > 0);
    (!enabled).then_some("picture.lock.glass")
}

pub(super) fn mode(s: &Settings) -> usize {
    s.materials
        .glass_mode
        .map_or(0, |n| usize::from(n.min(2)) + 1)
}

pub(super) fn select(s: &mut Settings, n: usize) {
    s.materials.glass_mode = [None, Some(0), Some(1), Some(2)][n.min(3)];
}
