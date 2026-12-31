//! 手持、掉落和着火的发光物照亮周围。开着时彩色手持光和世界里会动的光源各开局部灯，
//! 关着时手里的光全走手灯。探照灯和电路灯不归这一项管。
use super::{Ready, Spec, TOP_ONLY};
use crate::caps::{Channel, Channels, Level};
use crate::Renderer;

/// 世界里会动的光源一帧最多开几盏，给固定的灯留位置。两只手的彩灯不占这个数。
pub const MOVING_LIGHT_LIMIT: usize = 32;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "hand_light",
    switch: true,
    preset: TOP_ONLY,
    needs: Channels::of(&[Channel::LocalLights]),
    ready: Ready::Alone,
    lite: Level::Off,
    cost: "每帧多几盏会动的灯",
    running,
};

fn running(renderer: &Renderer) -> bool {
    let voxels = renderer.voxel.as_ref();
    voxels.is_some_and(|v| v.layered() && v.has_glow_lights())
}
