//! 水面。平面倒影尺寸在 `Detail::planar`，取样在 `shaders/top/steps_*.wgsl` 的 `ECHO_STEPS`、`TAPS_WAVE`，
//! 轻量画法的在 `shaders/lite/steps_*.wgsl` 的 `LITE_ECHO_STEPS`、`LITE_WAVES`。
use super::{Ready, Spec, RISING};
use crate::caps::{Channels, Item, Level};
use crate::voxel::effects::Effects;
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "water",
    switch: false,
    preset: RISING,
    needs: Channels::NONE,
    ready: Ready::Alone,
    lite: Level::Medium,
    cost: "倒影贴图显存、多画一遍水上景物和倒影步数",
    running,
};

fn running(r: &Renderer) -> bool {
    r.voxel
        .as_ref()
        .is_some_and(|v| v.effects.has(Effects::WATER))
        && r.scene_installed(Item::Water)
}
