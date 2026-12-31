//! 生物、玩家和机器部件画进最近几盏灯的阴影图。分层画法的灯阴影图本来就有，这一项只管往里叠会动的东西。
use super::{Ready, Spec, TOP_ONLY};
use crate::caps::{Channel, Channels, Level};
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "actor_shadows",
    switch: true,
    preset: TOP_ONLY,
    needs: Channels::of(&[Channel::LampMaps]),
    ready: Ready::Alone,
    lite: Level::Off,
    cost: "灯的阴影图随活物移动重画",
    running,
};

fn running(r: &Renderer) -> bool {
    r.voxel.as_ref().is_some_and(|v| v.lamp_movers_installed())
}
