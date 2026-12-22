//! 方块在载具上是什么：多重、多耐撞、是哪种部件，能不能被带走。
use mw_vehicle::{Cell, Part};
use mw_world::{BlockDef, BlockId, BlockRegistry, ToolKind, AIR, UNBREAKABLE};

/// 载具核心，右键它出发和驾驶。
pub const CORE: &str = "base:vehicle_core";
/// 车轮。
pub const WHEEL: &str = "base:vehicle_wheel";
/// 发动机。
pub const ENGINE: &str = "base:vehicle_engine";
/// 推进桨，朝车头方向推。
pub const PROPELLER: &str = "base:vehicle_propeller";
/// 升力桨，往上推。
pub const ROTOR: &str = "base:vehicle_rotor";
/// 机翼。
pub const WING: &str = "base:vehicle_wing";
/// 舵。
pub const FIN: &str = "base:vehicle_fin";
/// 气囊布。
pub const ENVELOPE: &str = "base:vehicle_envelope";
/// 加热器。
pub const BURNER: &str = "base:vehicle_burner";
/// 陀螺仪。
pub const GYRO: &str = "base:vehicle_gyro";

/// 载具坐标里“上”和“前”在 `mw_vehicle::DIRS` 里的次序。
const UP: u8 = 2;
const AHEAD: u8 = 5;

/// 部件的质量和耐撞，数值与原型一致。
const PARTS: [(&str, Cell); 10] = [
    (CORE, Cell::block(0.5, 96.0)),
    (WHEEL, Cell::part(0.6, 96.0, Part::Wheel)),
    (ENGINE, Cell::part(1.5, 96.0, Part::Engine)),
    (PROPELLER, Cell::part(0.3, 32.0, Part::Propeller(AHEAD))),
    (ROTOR, Cell::part(0.3, 32.0, Part::Propeller(UP))),
    (WING, Cell::part(0.07, 22.4, Part::Wing)),
    (FIN, Cell::part(0.07, 22.4, Part::Fin)),
    (ENVELOPE, Cell::part(0.04, 14.4, Part::Envelope)),
    (BURNER, Cell::part(0.8, 96.0, Part::Burner)),
    (GYRO, Cell::part(1.0, 112.0, Part::Gyro)),
];

/// 每种方块的载具属性，进游戏时算一次。
pub struct Catalog {
    cells: Vec<Option<Cell>>,
    solid: Vec<bool>,
    liquid: Vec<bool>,
    tough: Vec<f32>,
    core: Vec<bool>,
}

impl Catalog {
    /// 读方块表。`natural` 说明哪些是天然地形，它们不会被带走。
    #[must_use]
    pub fn read(
        registry: &dyn BlockRegistry,
        blocks: usize,
        natural: impl Fn(BlockId) -> bool,
    ) -> Self {
        let ids = || (0..blocks as u32).map(BlockId);
        Self {
            cells: ids()
                .map(|id| cell(registry, id).filter(|_| !natural(id)))
                .collect(),
            solid: ids().map(|id| registry.is_solid(id)).collect(),
            liquid: ids().map(|id| registry.is_liquid(id)).collect(),
            tough: ids().map(|id| toughness(registry, id)).collect(),
            core: ids()
                .map(|id| {
                    registry
                        .def(id)
                        .is_some_and(|d| family(registry, d) == CORE)
                })
                .collect(),
        }
    }

    /// 这种方块在载具上的样子；不能被带走的返回 `None`。
    #[must_use]
    pub fn cell(&self, id: BlockId) -> Option<Cell> {
        self.cells.get(id.0 as usize).copied().flatten()
    }

    /// 是不是载具核心。
    #[must_use]
    pub fn is_core(&self, id: BlockId) -> bool {
        self.core.get(id.0 as usize).copied().unwrap_or(false)
    }

    pub(crate) fn solid(&self, id: BlockId) -> bool {
        self.solid.get(id.0 as usize).copied().unwrap_or(true)
    }

    pub(crate) fn liquid(&self, id: BlockId) -> bool {
        self.liquid.get(id.0 as usize).copied().unwrap_or(false)
    }

    pub(crate) fn toughness(&self, id: BlockId) -> f32 {
        self.tough.get(id.0 as usize).copied().unwrap_or(f32::MAX)
    }
}

/// 方块的名字；有朝向的取整族的名字。
fn family<'a>(registry: &'a dyn BlockRegistry, d: &'a BlockDef) -> &'a str {
    let first = d.state.and_then(|s| registry.def(s.first));
    first.map_or(&d.name, |f| &f.name)
}

fn toughness(registry: &dyn BlockRegistry, id: BlockId) -> f32 {
    let Some(d) = registry.def(id) else {
        return f32::MAX;
    };
    match d.harvest.map(|h| h.kind) {
        _ if d.break_ms == UNBREAKABLE => f32::MAX,
        _ if d.translucent => 12.0,
        Some(ToolKind::Pickaxe) => 90.0,
        Some(ToolKind::Axe) => 48.0,
        Some(ToolKind::Shovel) => 30.0,
        None => 40.0,
    }
}

fn cell(registry: &dyn BlockRegistry, id: BlockId) -> Option<Cell> {
    let d = registry.def(id).filter(|_| id != AIR)?;
    let name = family(registry, d);
    if let Some((_, c)) = PARTS.iter().find(|(part, _)| *part == name) {
        return Some(*c);
    }
    // 会自己掉下来的、流动的、长在地上的和挖不动的都留在原地。
    if d.liquid || d.fluid.is_some() || d.falling || d.needs_support || d.break_ms == UNBREAKABLE {
        return None;
    }
    let mass = match d.harvest.map(|h| h.kind) {
        _ if !d.solid => 0.05,
        _ if d.translucent => 0.6,
        Some(ToolKind::Pickaxe) => 1.6,
        Some(ToolKind::Shovel) => 1.2,
        Some(ToolKind::Axe) | None => 0.5,
    };
    let mut c = Cell::block(mass, toughness(registry, id));
    c.solid = d.solid;
    Some(c)
}
