//! 从 `physics` 拆出：`armor_material_for_block`、`strip_orientation_from_def`、`armor_cell_input`。

use super::*;

/// 从冻结 [`PhysicsRegistry`] 查询方块名对应的各向异性装甲材料描述符。
///
/// 优先匹配同名 `MaterialId`，否则按方块材质族映射到默认装甲材料 preset。
#[must_use]
pub fn armor_material_for_block(
    physics: &PhysicsRegistry,
    block_name: &str,
) -> Option<(MaterialId, ArmorMaterialDef)> {
    let direct = MaterialId(block_name.to_owned());
    if let Some(def) = physics.armor_material(&direct) {
        return Some((direct, def));
    }
    let family = physics
        .block_physics(block_name)
        .or_else(|| default_block_physics_by_name(block_name))?
        .family;
    let preset_id = match family {
        MaterialFamily::Metal | MaterialFamily::HeavyMetal => "base:rolled_armor",
        MaterialFamily::Composite => "base:cross_ply",
        _ => return None,
    };
    let id = MaterialId(preset_id.to_owned());
    physics.armor_material(&id).map(|def| (id, def))
}

/// 根据方块定义与变体序号推导确定性的面内主条带轴向与板材基准法线。
#[must_use]
pub fn strip_orientation_from_def(def: &BlockDef, variant_offset: u32) -> (StripAxis, [i8; 3]) {
    let Some(state) = def.state else {
        return (StripAxis::X, [0, 1, 0]);
    };
    match state.kind {
        StateKind::Axis => match variant_offset % 3 {
            0 => (StripAxis::Y, [0, 0, 1]),
            1 => (StripAxis::X, [0, 1, 0]),
            _ => (StripAxis::Z, [1, 0, 0]),
        },
        StateKind::Facing4 | StateKind::Stairs => match variant_offset % 4 {
            0 => (StripAxis::X, [0, 0, -1]),
            1 => (StripAxis::Z, [1, 0, 0]),
            2 => (StripAxis::X, [0, 0, 1]),
            _ => (StripAxis::Z, [-1, 0, 0]),
        },
        StateKind::Facing6 | StateKind::Mounted => match variant_offset % 6 {
            0 => (StripAxis::X, [0, 0, -1]),
            1 => (StripAxis::Z, [1, 0, 0]),
            2 => (StripAxis::X, [0, 0, 1]),
            3 => (StripAxis::Z, [-1, 0, 0]),
            4 => (StripAxis::X, [0, 1, 0]),
            _ => (StripAxis::X, [0, -1, 0]),
        },
        _ => (StripAxis::X, [0, 1, 0]),
    }
}

/// 从冻结 [`PhysicsRegistry`] 与方块注册表构造纯蓝图 [`CellInput`]（不含任何损伤状态）。
#[must_use]
pub fn armor_cell_input(
    registry: &dyn BlockRegistry,
    id: BlockId,
    cell: LocalCell,
    physics: &PhysicsRegistry,
) -> Option<CellInput> {
    let def = registry.def(id)?;
    let name = def
        .state
        .and_then(|s| registry.def(s.first))
        .map_or(def.name.as_str(), |f| f.name.as_str());
    let (material, armor_def) = armor_material_for_block(physics, name)?;
    let offset = def
        .state
        .and_then(|s| id.0.checked_sub(s.first.0))
        .unwrap_or(0);
    let (axis, plate_normal) = strip_orientation_from_def(def, offset);
    Some(CellInput {
        cell,
        material,
        axis,
        plate_normal,
        thickness: shape_volume_fraction(&def.shape).clamp(0.1, 1.0),
        armor_def,
    })
}
