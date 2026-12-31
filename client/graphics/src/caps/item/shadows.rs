//! 太阳阴影。阴影图的尺寸在 `Tier::shadow_map`，取样次数在 `shaders/top/steps_*.wgsl` 的 `SUN_*`，
//! 轻量画法的在 `shaders/lite/steps_*.wgsl` 的 `LITE_SHADOW_TAPS`。
use super::{Ready, Spec, RISING};
use crate::caps::{Channel, Channels, Item, Level};
use crate::voxel::effects::Effects;
use crate::voxel::VoxelRenderer;
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "shadows",
    switch: false,
    preset: RISING,
    needs: Channels::of(&[Channel::SunShadow]),
    ready: Ready::Alone,
    lite: Level::Medium,
    cost: "阴影图显存和每像素取样次数",
    running,
};

fn running(r: &Renderer) -> bool {
    let on = |v: &VoxelRenderer| v.effects.has(Effects::SHADOW) && v.tier().shadow_map().is_some();
    r.voxel.as_ref().is_some_and(on) && r.scene_installed(Item::Shadows)
}
