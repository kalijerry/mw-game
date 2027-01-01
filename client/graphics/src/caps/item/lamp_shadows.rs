//! 没分到阴影图的灯用体素网格查遮挡，盏数在 `grid::Tracing::lamps`。
//! 最近几盏灯的阴影图不归这一项：低档起就有，关掉这一项也还在。
use super::{Ready, Spec, TRACED};
use crate::caps::{Channel, Channels, Level};
use crate::Renderer;

/// 这一项的说明。
pub(super) const SPEC: Spec = Spec {
    key: "lamp_shadows",
    switch: false,
    preset: TRACED,
    needs: Channels::of(&[Channel::Geometry, Channel::VoxelGrid]),
    ready: Ready::Alone,
    lite: Level::Off,
    cost: "体素网格（和反射、间接光共用）和每像素查几盏灯",
    running,
};

impl crate::voxel::pack::Tier {
    pub(crate) fn detailed_lamps(self) -> bool {
        super::CINEMA_ONLY[crate::caps::tier_index(self)].on()
    }
}

fn running(r: &Renderer) -> bool {
    r.grid.is_some() && r.tracing().steps > 0 && r.tracing().lamps > 0
}
