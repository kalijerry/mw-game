//! 生物、玩家和机器部件画进最近几盏灯的阴影图。做好后改 `ready` 和 `running`。
use super::{Ready, Spec, TOP_ONLY};
use crate::caps::{Channel, Channels, Level};
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "actor_shadows",
    switch: true,
    preset: TOP_ONLY,
    needs: Channels::of(&[Channel::LampMaps]),
    ready: Ready::Planned,
    lite: Level::Off,
    cost: "灯的阴影图随活物移动重画",
    running,
};

fn running(_: &Renderer) -> bool {
    false
}
