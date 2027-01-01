//! 水面。平面倒影尺寸在 `Detail::planar`，取样在 `shaders/top/steps_*.wgsl` 的 `ECHO_STEPS`、`TAPS_WAVE`，
//! 轻量画法的在 `shaders/lite/steps_*.wgsl` 的 `LITE_ECHO_STEPS`、`LITE_WAVES`。
use super::{Ready, Spec, CINEMA_ONLY, RISING};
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
    cost: "倒影贴图显存、水上景物重绘、倒影步数与影视档近景波峰求交",
    running,
};

fn running(r: &Renderer) -> bool {
    r.voxel
        .as_ref()
        .is_some_and(|v| v.effects.has(Effects::WATER))
        && r.scene_installed(Item::Water)
}

impl Level {
    /// 按已经落地的水面单项判断，也支持高档中单独把水面调到影视。
    pub(crate) fn water_biomes(self) -> bool {
        CINEMA_ONLY[self as usize].on()
    }
}
