//! 从共用的 DDA 查询生成专供倒影的细砖变体，灯光查询仍直接用原函数。

const QUERY_BEGIN: &str = "// GRID_QUERY_BEGIN\n";
const QUERY_END: &str = "// GRID_QUERY_END";
const OCCUPANCY_BEGIN: &str = "            // GRID_OCCUPANCY_BEGIN\n";
const OCCUPANCY_END: &str = "                // GRID_OCCUPANCY_END\n";
const REFLECTION: &str = "return walk_grid_query(start, dir, wide, reach, lamp, false, false);";
const MASK: &str = include_str!("../../shaders/top/voxel_brick_mask.wgsl");
const LOOKUP: &str = include_str!("../../shaders/top/voxel_bricks.wgsl");

pub(in crate::voxel) fn expand(source: String) -> String {
    let Some((_, query)) = source.split_once(QUERY_BEGIN) else {
        return source;
    };
    let Some((query, _)) = query.split_once(QUERY_END) else {
        return source;
    };
    let Some((head, lookup)) = query.split_once(OCCUPANCY_BEGIN) else {
        return source;
    };
    let Some((_, tail)) = lookup.split_once(OCCUPANCY_END) else {
        return source;
    };
    let head = head
        .replace("fn walk_grid_query(", "fn walk_grid_sparse(")
        .replace("let v = base +", "var v = base +");
    let reflection = REFLECTION.replace("walk_grid_query", "walk_grid_sparse");
    source.replace(REFLECTION, &reflection) + &head + LOOKUP + tail + MASK
}
