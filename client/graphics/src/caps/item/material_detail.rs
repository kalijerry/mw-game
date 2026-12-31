//! 材质凹凸和墙角暗处。取样在 `shaders/top/steps_*.wgsl` 的 `BUMPS`、`CONTACT_*`。低档的凹凸次数是 0。
use super::{Ready, Spec, RISING};
use crate::caps::{Channels, Item, Level};
use crate::voxel::effects::Effects;
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "material_detail",
    switch: false,
    preset: RISING,
    needs: Channels::NONE,
    ready: Ready::Alone,
    lite: Level::Medium,
    cost: "每像素多读几次材质贴图和深度",
    running,
};

fn running(r: &Renderer) -> bool {
    r.voxel
        .as_ref()
        .is_some_and(|v| v.effects.has(Effects::RELIEF))
        && r.scene_installed(Item::MaterialDetail)
}
