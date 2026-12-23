//! 方块物理属性查询、外形体积分数推导与只读动态载货质量汇聚接口。
//!
//! - 优先从冻结的 [`PhysicsRegistry`] 读取材质本征密度、外形体积分数、阻力系数与水密性；
//! - 未显式登记时按方块族名回退到决策 0013 第四节材质族默认值（再回退到工具/透明度分类）；
//! - 默认 `volume_fraction` 由 `mw-world` 方块 [`Shape`]（`1/32` 格 `Aabb`）几何计算得出；
//! - [`CargoMassSource`] 只定义只读质量汇聚视图，不复制或持有任何箱子/储罐库存所有权。
use mw_armor::{CellInput, LocalCell, StripAxis};
use mw_physics::{ArmorMaterialDef, BlockPhysicsDef, MaterialFamily, MaterialId, PhysicsRegistry};
use mw_vehicle::{CargoMassDelta, Cell};
use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Shape, StateKind, ToolKind, UNITS};

/// 只读动态载货质量汇聚接口：汇总载具各格容器、储罐或机器内的附加质量与偏移。
///
/// 实现方须直接读取既有账本（如 `pocket` 对应的箱子/储罐内容），不得复制库存所有权。
pub trait CargoMassSource {
    /// 返回当前载具上全部附加质量条目（按格坐标与局部偏移表达）。
    fn cargo_mass_deltas(&self) -> Vec<CargoMassDelta>;
}

/// 构造经校验的单个动态载货质量增量；质量为零或非有限/负数时返回 `None`。
#[must_use]
pub fn cargo_delta_for_cell(
    cell: [i32; 3],
    mass: f32,
    local_offset: [f32; 3],
) -> Option<CargoMassDelta> {
    if !mass.is_finite() || mass <= 0.0 || !local_offset.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(CargoMassDelta {
        cell,
        mass,
        local_offset,
    })
}

/// 汇总只读载货质量来源，返回总附加质量（`f64`）与按格坐标稳定排序的有效增量列表。
#[must_use]
pub fn aggregate_cargo_mass(source: &dyn CargoMassSource) -> (f64, Vec<CargoMassDelta>) {
    let mut deltas: Vec<CargoMassDelta> = source
        .cargo_mass_deltas()
        .into_iter()
        .filter(|d| d.is_valid() && d.mass > 0.0)
        .collect();
    deltas.sort_by_key(|d| d.cell);
    let total = deltas.iter().map(|d| f64::from(d.mass)).sum();
    (total, deltas)
}

/// 由 `mw-world` 方块几何 [`Shape`] 推导外形体积分数（`0.0..=1.0`）。
///
/// - [`Shape::Full`] 返回 `1.0`；
/// - [`Shape::Boxes`] 与 [`Shape::Parts`] 在 `32×32×32` 网格上求并集占空比（半砖 `0.5`、楼梯 `0.75`）；
/// - [`Shape::Cross`] 返回较小的交叉面片等效占空比。
#[must_use]
pub fn shape_volume_fraction(shape: &Shape) -> f32 {
    match shape {
        Shape::Full => 1.0,
        Shape::Boxes(boxes) => boxes_volume_fraction(boxes),
        Shape::Parts(parts) => boxes_volume_fraction(parts.core_aabbs()),
        Shape::Cross(aabb) => cross_volume_fraction(*aabb),
    }
}

fn aabb_volume(a: Aabb) -> u32 {
    let dx = u32::from(a.max[0].saturating_sub(a.min[0]));
    let dy = u32::from(a.max[1].saturating_sub(a.min[1]));
    let dz = u32::from(a.max[2].saturating_sub(a.min[2]));
    dx * dy * dz
}

fn boxes_volume_fraction(boxes: &[Aabb]) -> f32 {
    const TOTAL: f32 = (UNITS as u32 * UNITS as u32 * UNITS as u32) as f32;
    match boxes {
        [] => 0.0,
        &[single] => (aabb_volume(single) as f32 / TOTAL).clamp(0.0, 1.0),
        many => {
            // `32×32×32 = 32768` 位正好装进 1024 个 `u32`（4 KiB 栈内存，无堆分配），精确去重。
            let mut bits = [0u32; 1024];
            for &b in many {
                let x0 = usize::from(b.min[0].min(UNITS));
                let x1 = usize::from(b.max[0].min(UNITS));
                let y0 = usize::from(b.min[1].min(UNITS));
                let y1 = usize::from(b.max[1].min(UNITS));
                let z0 = usize::from(b.min[2].min(UNITS));
                let z1 = usize::from(b.max[2].min(UNITS));
                if x0 >= x1 || y0 >= y1 || z0 >= z1 {
                    continue;
                }
                let x_mask = (!0u32) >> (32 - (x1 - x0)) << x0;
                for y in y0..y1 {
                    for z in z0..z1 {
                        bits[y * 32 + z] |= x_mask;
                    }
                }
            }
            let filled: u32 = bits.iter().map(|w| w.count_ones()).sum();
            (filled as f32 / TOTAL).clamp(0.0, 1.0)
        }
    }
}

fn cross_volume_fraction(aabb: Aabb) -> f32 {
    const TOTAL: f32 = (UNITS as u32 * UNITS as u32 * UNITS as u32) as f32;
    let vol_ratio = aabb_volume(aabb) as f32 / TOTAL;
    // 交叉植物由两片极薄面片组成，取包围盒体积的 10% 并限制在合理薄片区间。
    (vol_ratio * 0.10).clamp(0.02, 0.20)
}

/// 按冻结物理注册表或决策 0013 默认材质表解析方块物理属性，并结合外形体积分数构建 [`Cell`]。
pub(crate) fn block_cell(
    _registry: &dyn BlockRegistry,
    def: &BlockDef,
    family_name: &str,
    toughness: f32,
    physics: Option<&PhysicsRegistry>,
) -> Cell {
    let shape_vf = shape_volume_fraction(&def.shape);
    let prop = physics
        .and_then(|p| p.block_physics(family_name))
        .or_else(|| default_block_physics_by_name(family_name))
        .unwrap_or_else(|| fallback_block_physics(def));
    let volume_fraction = match def.shape {
        Shape::Full => prop.volume_fraction,
        _ => (prop.volume_fraction * shape_vf).clamp(0.0, 1.0),
    };
    let mass = prop
        .per_cell_mass_override
        .unwrap_or(prop.density * volume_fraction);
    let watertight = def.solid && prop.watertight;
    let mut c =
        Cell::block(mass, toughness).with_physics(volume_fraction, prop.drag_coeff, watertight);
    c.solid = def.solid;
    c
}

/// 决策 0013 第四节默认材质族推断（未在冻结注册表显式登记时的回退规则）。
fn default_block_physics_by_name(name: &str) -> Option<BlockPhysicsDef> {
    let stem = name.split_once(':').map_or(name, |(_, s)| s);
    let family = if stem == "air" {
        MaterialFamily::Air
    } else if stem == "water" {
        MaterialFamily::Fluid
    } else if stem.contains("envelope")
        || stem.contains("wool")
        || stem.contains("cloth")
        || stem.contains("canvas")
    {
        MaterialFamily::Cloth
    } else if stem.contains("lead") || stem.contains("ballast") {
        MaterialFamily::Ballast
    } else if stem.contains("copper") || stem.contains("brass") {
        MaterialFamily::HeavyMetal
    } else if stem.contains("iron") || stem.contains("steel") {
        MaterialFamily::Metal
    } else if stem.contains("aluminum") || stem.contains("composite") {
        MaterialFamily::Composite
    } else if stem.contains("glass") {
        MaterialFamily::Glass
    } else if stem.contains("stone")
        || stem.contains("cobble")
        || stem.contains("concrete")
        || stem.contains("brick")
    {
        MaterialFamily::Stone
    } else if stem.contains("plank") || stem.contains("log") || stem.contains("wood") {
        MaterialFamily::Wood
    } else {
        return None;
    };
    Some(BlockPhysicsDef::for_family(family))
}

fn fallback_block_physics(def: &BlockDef) -> BlockPhysicsDef {
    if !def.solid {
        return BlockPhysicsDef {
            family: MaterialFamily::Cloth,
            density: 0.05,
            volume_fraction: 1.0,
            drag_coeff: 0.6,
            watertight: false,
            per_cell_mass_override: None,
        };
    }
    if def.translucent {
        return BlockPhysicsDef::for_family(MaterialFamily::Glass);
    }
    match def.harvest.map(|h| h.kind) {
        Some(ToolKind::Pickaxe) => BlockPhysicsDef::for_family(MaterialFamily::Stone),
        Some(ToolKind::Shovel) => BlockPhysicsDef {
            family: MaterialFamily::Stone,
            density: 1.20,
            volume_fraction: 1.0,
            drag_coeff: 1.05,
            watertight: true,
            per_cell_mass_override: None,
        },
        Some(ToolKind::Shears) => BlockPhysicsDef {
            family: MaterialFamily::Cloth,
            density: 0.20,
            volume_fraction: 1.0,
            drag_coeff: 1.20,
            watertight: false,
            per_cell_mass_override: None,
        },
        Some(ToolKind::Axe) | None => BlockPhysicsDef::for_family(MaterialFamily::Wood),
    }
}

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
