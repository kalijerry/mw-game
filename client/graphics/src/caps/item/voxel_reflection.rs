//! 体素反射。步数、距离和射线数在 `grid::Tracing` 的 `steps`、`reach`、`rough`、`rays`。
use super::{Ready, Spec, TRACED};
use crate::caps::{Channel, Channels, Level};
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "voxel_reflection",
    switch: false,
    preset: TRACED,
    needs: Channels::of(&[Channel::Depth, Channel::Geometry, Channel::VoxelGrid]),
    ready: Ready::WithTier,
    lite: Level::Off,
    cost: "体素网格（和灯影、间接光共用）、反射历史和每像素射线",
    running,
};

fn running(r: &Renderer) -> bool {
    r.grid.is_some() && r.tracing().steps > 0
}
