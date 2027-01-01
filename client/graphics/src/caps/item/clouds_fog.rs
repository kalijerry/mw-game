//! 云和雾。云图尺寸在 `Detail::cloud_shrink`，步数在 `shaders/top/steps_*.wgsl` 的 `CLOUD_*`、`AIR_*`，
//! 轻量画法的在 `shaders/lite/steps_*.wgsl` 的 `LITE_CLOUD_*`。
use super::{Ready, Spec, RISING};
use crate::caps::{Channels, Item, Level};
use crate::voxel::effects::Effects;
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "clouds_fog",
    switch: false,
    preset: RISING,
    needs: Channels::NONE,
    ready: Ready::Alone,
    lite: Level::Medium,
    cost: "云图显存和每条视线的步数",
    running,
};

fn running(r: &Renderer) -> bool {
    r.voxel
        .as_ref()
        .is_some_and(|v| v.effects.has(Effects::CLOUDS))
        && r.scene_installed(Item::CloudsFog)
}

impl Level {
    pub(crate) const fn weather_clouds(self) -> bool {
        super::CINEMA_ONLY[self as usize].on()
    }
}
