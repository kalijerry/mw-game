//! 俯视地图：按列记住地表、渲染成小地图与全屏地图的像素，并提供聊天坐标解析和只读叠加标记投影。
//! 个人路标、死亡点在路标域 `mw-mod-waypoints`，不在这里。
//!
//! 本包不依赖任何其他包。世界数据通过 [`MapSource`] 一列一列地读进来，调用方（桌面客户端的
//! `map_source`）负责把真实世界适配成它。勘探图层与知识等级归 `mw-survey`，宿主经
//! [`OverlayMarker`] 单向投影到地图上。渲染产出 RGBA 像素，怎么画到屏幕上不在本包里。
//! 地图永远是北在上，北为 -Z，东为 +X。

#![warn(missing_docs)]

pub mod cache;
pub mod column;
pub mod coords;
pub mod follow;
pub mod instruments;
pub mod overlay;
pub mod overlay_query;
pub mod palette;
pub mod region;
pub mod render;
pub mod sheet;
mod sheet_codec;
pub mod sheet_store;
pub mod sheet_wall;
pub mod sweep;
pub mod view;

pub use cache::MapCache;
pub use column::{Column, MapSource};
pub use coords::{parse_coords, CoordSpan};
pub use follow::FollowMap;
pub use instruments::{
    clock_phase, decode_map_id, decode_pos, encode_map_id, encode_pos, needle_angle_rad,
    ClockPhase, SpyglassState, COMPASS_DIM_KEY, COMPASS_POS_KEY, MAP_ID_KEY, SPYGLASS_FOV_SCALE,
};
pub use overlay::{MarkerKind, OverlayMarker};
pub use overlay_query::{
    pick_badge_at, pick_marker_at, project_to_viewport, query_badges_in_bounds,
    query_markers_in_bounds, MapBounds, MarkerBadge, MarkerStatus,
};
pub use palette::color_of;
pub use region::{region_of, Region, RegionPos, REGION};
pub use render::{render, Image, Relief};
pub use sheet::{
    cells_per_pixel, sheet_span, snap_center, BannerMark, MapSheet, MAX_SCALE, SHEET_SIZE,
};
pub use sheet_store::MapSheetStore;
pub use sheet_wall::{
    composite_mosaic, mosaic_groups, FrameEntry, MosaicGroup, WallFrameStore, WallTile,
};
pub use sweep::Sweep;
pub use view::Viewport;
