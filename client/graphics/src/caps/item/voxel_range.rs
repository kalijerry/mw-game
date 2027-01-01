//! 只有分层画法且有体素网格使用者时才分配。
use super::{Ready, Spec, CINEMA_ONLY};
use crate::caps::{Channel, Channels, Level};

pub(super) const SPEC: Spec = Spec {
    key: "voxel_range",
    switch: false,
    preset: CINEMA_ONLY,
    needs: Channels::of(&[Channel::Depth, Channel::Geometry, Channel::VoxelGrid]),
    ready: Ready::Alone,
    lite: Level::Off,
    cost: "近景格和远距遮挡共用体素缓冲，影视档最多约 126 MiB",
    running: |r| r.grid.as_ref().is_some_and(|g| g.range().outer != 0),
};
