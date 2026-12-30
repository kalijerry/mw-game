//! 给支持尾部遮挡位图的设备接入细砖查询。
const BASE: &str = "return walk_grid_query(start, dir, 0., reach, lamp, require_ready, true);";
const SPECIALIZED: &str = "if !require_ready && lamp.x != NO_LAMP.x {\n        return walk_grid_sparse_visibility(start, dir, reach, lamp);\n    }";
const VISIBILITY: &str = include_str!("../../shaders/top/voxel_bricks.wgsl");

const REFLECTION_BASE: &str =
    "walk_grid(start, dir, wide, select(tracing.reach, there, there >= 0.), NO_LAMP)";
const REFLECTION_CALL: &str =
    "walk_grid_reflection_bricks(start, dir, wide, select(tracing.reach, there, there >= 0.))";
const REFLECTION: &str = include_str!("../../shaders/top/voxel_reflection_bricks.wgsl");
const HIT_BEGIN: &str = "// GRID_REFLECTION_HIT_BEGIN\n";
const HIT_END: &str = "// GRID_REFLECTION_HIT_END";

pub(in crate::voxel) fn expand(source: String, reflection_bricks: bool) -> String {
    if !source.contains(BASE) {
        return source;
    }
    let source = source.replace(BASE, &format!("{SPECIALIZED}\n    {BASE}")) + "\n" + VISIBILITY;
    if reflection_bricks {
        expand_reflection(source)
    } else {
        source
    }
}

fn expand_reflection(source: String) -> String {
    if !source.contains(REFLECTION_BASE) {
        return source;
    }
    let Some((_, hit)) = source.split_once(HIT_BEGIN) else {
        return source;
    };
    let Some((hit, _)) = hit.split_once(HIT_END) else {
        return source;
    };
    let reflection = REFLECTION.replace("// REFLECTION_BRICK_HIT", hit.trim_end());
    source.replace(REFLECTION_BASE, REFLECTION_CALL) + "\n" + &reflection
}
