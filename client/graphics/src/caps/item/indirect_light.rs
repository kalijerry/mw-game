//! 探针间接光，由附加通道提供，见 `SceneEffect::indirect`。射线数和步数归那个通道自己管。
use super::{Ready, Spec, TRACED};
use crate::caps::{Channel, Channels, Level};
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "indirect_light",
    switch: false,
    preset: TRACED,
    needs: Channels::of(&[Channel::Geometry, Channel::VoxelGrid]),
    ready: Ready::WithTier,
    lite: Level::Off,
    cost: "体素网格（和反射、灯影共用）、探针贴图和每帧固定条数的射线",
    running,
};

fn running(r: &Renderer) -> bool {
    r.effects.iter().any(|(_, e)| e.indirect().is_some())
}
