//! 自动连体建筑组件：石墙、栅栏、金属栏杆、玻璃板与三轴铁链的通用连接规则与标准盒子形状。
//!
//! 网格生成、准星点选与单机/服务端碰撞盒共用本模块的形状与连接判定。

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{BlockPos, Face};
use crate::parts::{rotate_arm, Arms, PartBox, PartsShape};
use crate::state::{Aabb, Shape, UNITS};
use crate::tilt::Tilt;
use crate::world::BlockAccess;

/// 金属栏杆连接组（避开 `0..=9` 管线与库网、`23` 低温管、`24..=27` 信号线、`28` 直传轴、`29` 铁轨、`30` 栅栏、`31` 玻璃板）。
pub const BARS_GROUP: u8 = 21;
/// 石墙连接组（避开既有连接组 `0..=9` 与 `23..=31`）。
pub const WALL_GROUP: u8 = 22;
/// 栅栏连接组（与默认资源包 `walk_links.txt` 对齐）。
pub const FENCE_GROUP: u8 = 30;
/// 玻璃板连接组（与默认资源包 `walk_links.txt` 对齐）。
pub const PANE_GROUP: u8 = 31;

/// 四个水平方向在 `Face::ALL` 中的位掩码（`+X`, `-X`, `+Z`, `-Z`）。
const HORIZ_MASK: u8 = 0b11_0011;
/// 东西直连掩码（`+X | -X`）。
const EW_MASK: u8 = 0b00_0011;
/// 南北直连掩码（`+Z | -Z`）。
const NS_MASK: u8 = 0b11_0000;

/// 是否属于水平四向自动连体建筑组件组。
pub fn is_connector_group(group: u8) -> bool {
    matches!(group, BARS_GROUP | WALL_GROUP | FENCE_GROUP | PANE_GROUP)
}

/// 栅栏与矮石墙高度超过一格，防止角色直接跳过。不含 `plant_wall` 等整格厂房墙体。
pub fn is_barrier_name(name: &str) -> bool {
    (name.starts_with("base:fence_") && !name.ends_with("_open"))
        || matches!(name, "base:stone_wall" | "base:cobble_wall")
}

/// 是否为栅栏门方块。
fn is_fence_gate_name(name: &str) -> bool {
    let body = name.split_once(':').map_or(name, |(_, rest)| rest);
    body.starts_with("fence_gate_")
}

/// 判断水平方向上连接组 `own_group` 能否连向相邻方块 `nb`。
pub fn connector_links(
    registry: &dyn BlockRegistry,
    own_group: u8,
    face: Face,
    nb: BlockId,
) -> bool {
    if matches!(face, Face::PosY | Face::NegY) {
        return false;
    }
    let Some(def) = registry.def(nb) else {
        return false;
    };
    let nb_group = match &def.shape {
        Shape::Parts(p) => p.arms().map(|a| a.group),
        _ => None,
    };
    if nb_group == Some(own_group) {
        return true;
    }
    let pair_bars_pane = matches!(
        (own_group, nb_group),
        (BARS_GROUP, Some(PANE_GROUP)) | (PANE_GROUP, Some(BARS_GROUP))
    );
    if pair_bars_pane || def.link_groups & (1 << own_group) != 0 {
        return true;
    }
    if matches!(own_group, FENCE_GROUP | WALL_GROUP) && is_fence_gate_name(&def.name) {
        return true;
    }
    if own_group == PANE_GROUP && def.solid && def.translucent && matches!(def.shape, Shape::Full) {
        return true;
    }
    def.solid && registry.face_occludes(nb, face.opposite())
}

/// 判断石墙在 `pos`（水平连接掩码为 `mask`）是否需要突出立柱。
///
/// 孤立、断头、转角、T 字、十字交汇，以及正上方有受力方块（实心块、墙、灯笼、火把、铁链、铜钟、告示牌等）
/// 时显示立柱；纯东西或纯南北平直延伸且顶端无受力时切换为平直矮墙。
pub fn wall_has_post(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
    mask: u8,
) -> bool {
    let h = mask & HORIZ_MASK;
    if h != EW_MASK && h != NS_MASK {
        return true;
    }
    let Some(up) = world.block(pos.neighbor(Face::PosY)) else {
        return false;
    };
    if up == AIR {
        return false;
    }
    if registry.is_solid(up) {
        return true;
    }
    registry.def(up).is_some_and(|d| {
        let body = d
            .name
            .split_once(':')
            .map_or(d.name.as_str(), |(_, rest)| rest);
        body.split('_')
            .any(|t| matches!(t, "lantern" | "torch" | "bell" | "chain" | "sign"))
    })
}

/// 无立柱平直石墙的中段盒子，与两侧连接臂严丝合缝拼接（无重叠、无裂缝）。
pub(crate) fn wall_center_aabb(mask: u8) -> Aabb {
    match mask & HORIZ_MASK {
        EW_MASK => Aabb::new([8, 0, 10], [24, 28, 22]),
        NS_MASK => Aabb::new([10, 0, 8], [22, 28, 24]),
        _ => Aabb::new([8, 0, 8], [24, UNITS, 24]),
    }
}

fn part(min: [u8; 3], max: [u8; 3], textures: [u32; 6]) -> PartBox {
    PartBox {
        aabb: Aabb::new(min, max),
        textures,
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    }
}

fn horiz_arms(group: u8, east_boxes: &[PartBox]) -> Arms {
    Arms {
        group,
        boxes: Face::ALL.map(|f| match f {
            Face::PosY | Face::NegY => Vec::new(),
            _ => rotate_arm(east_boxes, f),
        }),
    }
}

/// 构造栅栏默认自动连体形状（中心柱 + 水平双横杆）。
pub fn fence_shape(textures: [u32; 6]) -> PartsShape {
    let core = vec![part([12, 0, 12], [20, UNITS, 20], textures)];
    let east = [
        part([20, 10, 14], [UNITS, 16, 18], textures),
        part([20, 22, 14], [UNITS, 28, 18], textures),
    ];
    PartsShape::new(core, Some(horiz_arms(FENCE_GROUP, &east))).expect("栅栏形状合法")
}

/// 构造石墙默认自动连体形状（中心柱 16×32×16，平直无受力时由 `parts_boxes` 切为 28/32 高中段）。
pub fn wall_shape(textures: [u32; 6]) -> PartsShape {
    let core = vec![part([8, 0, 8], [24, UNITS, 24], textures)];
    let east = [part([24, 0, 10], [UNITS, 28, 22], textures)];
    PartsShape::new(core, Some(horiz_arms(WALL_GROUP, &east))).expect("石墙形状合法")
}

/// 构造金属栏杆默认自动连体形状（中心细柱 + 水平 4 向栏片）。
pub fn bars_shape(textures: [u32; 6]) -> PartsShape {
    let core = vec![part([14, 0, 14], [18, UNITS, 18], textures)];
    let east = [part([18, 0, 14], [UNITS, UNITS, 18], textures)];
    PartsShape::new(core, Some(horiz_arms(BARS_GROUP, &east))).expect("栏杆形状合法")
}

/// 构造玻璃板默认自动连体形状（水平 4 向薄板）。
pub fn pane_shape(textures: [u32; 6]) -> PartsShape {
    let core = vec![part([14, 0, 14], [18, UNITS, 18], textures)];
    let east = [part([18, 0, 14], [UNITS, UNITS, 18], textures)];
    PartsShape::new(core, Some(horiz_arms(PANE_GROUP, &east))).expect("玻璃板形状合法")
}

/// 构造三轴铁链的盒子（`axis_index`: 0 沿 y、1 沿 x、2 沿 z）。
pub fn chain_boxes(axis_index: u8) -> Vec<Aabb> {
    let b = match axis_index {
        1 => Aabb::new([0, 13, 13], [UNITS, 19, 19]),
        2 => Aabb::new([13, 13, 0], [19, 19, UNITS]),
        _ => Aabb::new([13, 0, 13], [19, UNITS, 19]),
    };
    vec![b]
}
