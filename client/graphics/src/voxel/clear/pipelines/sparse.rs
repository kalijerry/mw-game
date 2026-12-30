//! 给支持尾部遮挡位图的设备接入灯光专用查询。
const BASE: &str = "return walk_grid_query(start, dir, 0., reach, lamp, require_ready, true);";
const SPECIALIZED: &str = "if !require_ready && lamp.x != NO_LAMP.x {\n        return walk_grid_sparse_visibility(start, dir, reach, lamp);\n    }";
const VISIBILITY: &str = include_str!("../../shaders/top/voxel_bricks.wgsl");

pub(in crate::voxel) fn expand(source: String) -> String {
    if !source.contains(BASE) {
        return source;
    }
    source.replace(BASE, &format!("{SPECIALIZED}\n    {BASE}")) + "\n" + VISIBILITY
}
