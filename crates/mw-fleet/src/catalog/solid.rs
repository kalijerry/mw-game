//! 从 `catalog` 拆出：`solid`、`liquid`、`toughness` 等。

use super::*;

/// 方块的名字；有朝向的取整族的名字。
pub(super) fn family<'a>(registry: &'a dyn BlockRegistry, d: &'a BlockDef) -> &'a str {
    let first = d.state.and_then(|s| registry.def(s.first));
    first.map_or(&d.name, |f| &f.name)
}

pub(super) fn ahead(registry: &dyn BlockRegistry, id: BlockId) -> Option<Heading> {
    let first = registry.def(id)?.state?.first;
    let facing = id.0.checked_sub(first.0)? as usize;
    // 正面朝着放它的人，车头在正面的反方向。
    Heading::ALL.get((facing + 2) % 4).copied()
}

/// 编号里的朝向次序是北、东、南、西，与 [`Heading::ALL`] 相同。
pub(super) fn turned(registry: &dyn BlockRegistry, id: BlockId) -> Option<[BlockId; 4]> {
    if let Some(Body::Fill(link)) = registry.body(id) {
        // 整机的占位格记着往哪边找主格，也要跟着转。
        let turn = |by: u8| mw_world::body::turned(*link, (4 - by) % 4);
        let all = [0, 1, 2, 3].map(|by| fill_block(registry, turn(by)).unwrap_or(id));
        return (all != [id; 4]).then_some(all);
    }
    let state = registry.def(id)?.state?;
    let now = u8::try_from(id.0.checked_sub(state.first.0)?).ok()?;
    let turn = |by: u8| match state.kind {
        StateKind::Facing4 | StateKind::Facing6 | StateKind::Mounted if now < 4 => {
            (now + 4 - by) % 4
        }
        StateKind::Stairs => now / 4 * 4 + (now % 4 + 4 - by) % 4,
        StateKind::Axis if by % 2 == 1 && now > 0 => 3 - now,
        _ => now,
    };
    let all = [0, 1, 2, 3].map(|by| registry.variant(state.first, turn(by)).unwrap_or(id));
    (all != [id; 4]).then_some(all)
}

pub(super) fn leans(registry: &dyn BlockRegistry, id: BlockId) -> Option<[i32; 3]> {
    let needs = registry.def(id)?.needs_support;
    needs.then(|| support_face(registry, id).normal())
}

pub(super) fn toughness(registry: &dyn BlockRegistry, id: BlockId) -> f32 {
    let Some(d) = registry.def(id) else {
        return f32::MAX;
    };
    match d.harvest.map(|h| h.kind) {
        _ if d.break_ms == UNBREAKABLE => f32::MAX,
        _ if d.translucent => 12.0,
        Some(ToolKind::Pickaxe) => 90.0,
        Some(ToolKind::Axe | ToolKind::Mattock) => 48.0,
        // 多用工具不会出现在方块门槛里。
        Some(ToolKind::Multi) => 48.0,
        Some(ToolKind::Shovel) => 30.0,
        // 布、树叶这类。
        Some(ToolKind::Shears) => 12.0,
        None => 40.0,
    }
}

/// 轻蒙皮：质量和耐撞（数量暂定）。钛最耐撞，复合材料最轻，铝最便宜。
fn hull(name: &str) -> Option<Cell> {
    let (mass, toughness) = match name {
        "base:vehicle_hull_aluminum" => (0.9, 70.0),
        "base:vehicle_hull_titanium" => (1.5, 150.0),
        "base:vehicle_hull_composite" => (0.5, 100.0),
        // 军舰钢板：一格是带肋骨的空心结构，比实心铁块轻得多；铆接的搭边多一点料。
        "base:iron_hull_riveted" => (1.0, 120.0),
        "base:iron_hull_welded" => (0.95, 120.0),
        "base:steel_hull_riveted" => (0.9, 170.0),
        "base:steel_hull_welded" => (0.85, 170.0),
        _ => return None,
    };
    Some(Cell::block(mass, toughness).lightweight())
}

pub(super) fn cell(
    registry: &dyn BlockRegistry,
    id: BlockId,
    physics: Option<&PhysicsRegistry>,
) -> Option<Cell> {
    let d = registry.def(id).filter(|_| id != AIR)?;
    let name = family(registry, d);
    if let Some((_, c)) = PARTS.iter().find(|(part, _)| *part == name) {
        return Some(*c);
    }
    if let Some(c) = hull(name) {
        return Some(c);
    }
    // 流动的和挖不动的都留在原地。
    if d.liquid || d.fluid.is_some() || d.break_ms == UNBREAKABLE {
        return None;
    }
    Some(physics::block_cell(
        registry,
        d,
        name,
        toughness(registry, id),
        physics,
    ))
}

impl Catalog {
    /// 该方块在物理上是不是实心。
    #[must_use]
    pub fn solid(&self, id: BlockId) -> bool {
        self.solid.get(id.0 as usize).copied().unwrap_or(true)
    }

    /// 该方块在物理上是不是液体。
    #[must_use]
    pub fn liquid(&self, id: BlockId) -> bool {
        self.liquid.get(id.0 as usize).copied().unwrap_or(false)
    }

    pub(crate) fn toughness(&self, id: BlockId) -> f32 {
        self.tough.get(id.0 as usize).copied().unwrap_or(f32::MAX)
    }
}
