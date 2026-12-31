//! 手持、掉落和着火的发光物照亮周围。做好后改 `ready` 和 `running`，盏数上限也放这个文件。
use super::{Ready, Spec, TOP_ONLY};
use crate::caps::{Channel, Channels, Level};
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "hand_light",
    switch: true,
    preset: TOP_ONLY,
    needs: Channels::of(&[Channel::LocalLights]),
    ready: Ready::Planned,
    lite: Level::Off,
    cost: "每帧多几盏会动的灯",
    running,
};

fn running(_: &Renderer) -> bool {
    false
}
