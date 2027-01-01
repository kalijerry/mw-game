//! 方块在载具上是什么：多重、多耐撞、是哪种部件，能不能被带走。
mod hull;
mod patch;
mod physics;

use crate::heading::Heading;
pub use hull::HULL_PLATES;
use mw_physics::PhysicsRegistry;
use mw_vehicle::{Cell, Part};
use mw_world::body::{fill_block, Body};
use mw_world::mount::support_face;
use mw_world::{BlockDef, BlockId, BlockRegistry, StateKind, ToolKind, AIR, UNBREAKABLE};
pub use physics::{
    aggregate_cargo_mass, armor_cell_input, armor_material_for_block, cargo_delta_for_cell,
    shape_volume_fraction, strip_orientation_from_def, CargoMassSource,
};
use std::collections::BTreeMap;
mod solid;
use solid::ahead;
use solid::cell;
use solid::family;
use solid::leans;
use solid::toughness;
use solid::turned;

/// 载具核心，右键它出发和驾驶。
pub const CORE: &str = "base:vehicle_core";
/// 车轮。
pub const WHEEL: &str = "base:vehicle_wheel";
/// 发动机。
pub const ENGINE: &str = "base:vehicle_engine";
/// 电动机，要供电。
pub const MOTOR: &str = "base:vehicle_motor";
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
/// 连通压载舱。部件质量为干重，水重由载具物理另计。
pub const BALLAST: &str = "base:vehicle_ballast";
/// 压载泵。
pub const PUMP: &str = "base:vehicle_pump";
/// 活动水密舱口。
pub const HATCH: &str = "base:vehicle_hatch";

/// 载具坐标里“上”和“前”在 `mw_vehicle::DIRS` 里的次序。
const UP: u8 = 2;
const AHEAD: u8 = 5;

/// 部件的质量和耐撞，数值与原型一致。
const PARTS: [(&str, Cell); 14] = [
    (CORE, Cell::block(0.5, 96.0)),
    (WHEEL, Cell::part(0.6, 96.0, Part::Wheel)),
    (ENGINE, Cell::part(1.5, 96.0, Part::Engine)),
    (MOTOR, Cell::part(1.2, 96.0, Part::Motor)),
    (PROPELLER, Cell::part(0.3, 32.0, Part::Propeller(AHEAD))),
    (ROTOR, Cell::part(0.3, 32.0, Part::Propeller(UP))),
    (WING, Cell::part(0.07, 22.4, Part::Wing)),
    (FIN, Cell::part(0.07, 22.4, Part::Fin)),
    (ENVELOPE, Cell::part(0.04, 14.4, Part::Envelope)),
    (BURNER, Cell::part(0.8, 96.0, Part::Burner)),
    (GYRO, Cell::part(1.0, 112.0, Part::Gyro)),
    (BALLAST, Cell::part(0.75, 100.0, Part::Ballast)),
    (PUMP, Cell::part(0.5, 100.0, Part::Pump)),
    (HATCH, Cell::part(1.0, 100.0, Part::Hatch)),
];

/// 每种方块的载具属性，进游戏时算一次。
pub struct Catalog {
    cells: Vec<Option<Cell>>,
    solid: Vec<bool>,
    liquid: Vec<bool>,
    tough: Vec<f32>,
    core: Vec<bool>,
    /// 每种部件的全部朝向。
    parts: BTreeMap<BlockId, &'static str>,
    /// 天然地形。
    wild: Vec<bool>,
    /// 靠着哪一侧的邻格站住；自己站得住的为空。
    leans: Vec<Option<[i32; 3]>>,
    /// 有朝向的方块各转几个直角以后是哪一种，次序同 [`Heading::ALL`]。
    turned: BTreeMap<BlockId, [BlockId; 4]>,
    ahead: BTreeMap<BlockId, Heading>,
    /// 钢板的族名和铺设方向。
    plates: BTreeMap<BlockId, (&'static str, mw_armor::StripAxis)>,
}

impl Catalog {
    /// 读方块表。`natural` 说明哪些是天然地形：连成大片的是地面，零星几块才算载具上的。
    #[must_use]
    pub fn read(
        registry: &dyn BlockRegistry,
        blocks: usize,
        natural: impl Fn(BlockId) -> bool,
    ) -> Self {
        Self::read_with_physics(registry, blocks, natural, None)
    }

    /// 读方块表并优先使用冻结的 [`PhysicsRegistry`] 获取材质密度、阻力系数与水密性。
    #[must_use]
    pub fn read_with_physics(
        registry: &dyn BlockRegistry,
        blocks: usize,
        natural: impl Fn(BlockId) -> bool,
        physics: Option<&PhysicsRegistry>,
    ) -> Self {
        let ids = || (0..blocks as u32).map(BlockId);
        let is_core = |id| {
            registry
                .def(id)
                .is_some_and(|d| family(registry, d) == CORE)
        };
        let part = |id| {
            let name = family(registry, registry.def(id)?);
            let (part, _) = PARTS.iter().find(|(part, _)| *part == name)?;
            Some((id, *part))
        };
        Self {
            cells: ids().map(|id| cell(registry, id, physics)).collect(),
            wild: ids().map(natural).collect(),
            leans: ids().map(|id| leans(registry, id)).collect(),
            solid: ids().map(|id| registry.is_solid(id)).collect(),
            liquid: ids().map(|id| registry.is_liquid(id)).collect(),
            tough: ids().map(|id| toughness(registry, id)).collect(),
            core: ids().map(is_core).collect(),
            parts: ids().filter_map(part).collect(),
            turned: ids()
                .filter_map(|id| Some((id, turned(registry, id)?)))
                .collect(),
            ahead: ids()
                .filter(|id| is_core(*id))
                .filter_map(|id| Some((id, ahead(registry, id)?)))
                .collect(),
            plates: ids()
                .filter_map(|id| Some((id, hull::plate(registry, id)?)))
                .collect(),
        }
    }

    /// 换一套方块编号。`names[i]` 是新编号 `i` 在本表里的编号，本表没有的填 `None`：
    /// 它们带不走，当实心，撞不坏。存档里的编号和登记表不同时用。
    #[must_use]
    pub fn renumbered(&self, names: &[Option<BlockId>]) -> Self {
        let mut back = BTreeMap::new();
        for (i, old) in names.iter().enumerate() {
            if let Some(old) = old {
                back.entry(*old).or_insert(BlockId(i as u32));
            }
        }
        let each = || names.iter().copied();
        let known = |id: BlockId| back.get(&id).copied();
        Self {
            cells: each().map(|b| self.cell(b?)).collect(),
            solid: each().map(|b| b.is_none_or(|b| self.solid(b))).collect(),
            liquid: each().map(|b| b.is_some_and(|b| self.liquid(b))).collect(),
            tough: each()
                .map(|b| b.map_or(f32::MAX, |b| self.toughness(b)))
                .collect(),
            wild: each().map(|b| b.is_none_or(|b| self.wild(b))).collect(),
            leans: each().map(|b| self.leans(b?)).collect(),
            core: each().map(|b| b.is_some_and(|b| self.is_core(b))).collect(),
            parts: self
                .parts
                .iter()
                .filter_map(|(id, name)| Some((known(*id)?, *name)))
                .collect(),
            turned: self
                .turned
                .iter()
                .filter_map(|(id, all)| {
                    let id = known(*id)?;
                    Some((id, all.map(|b| known(b).unwrap_or(id))))
                })
                .collect(),
            ahead: self
                .ahead
                .iter()
                .filter_map(|(id, way)| Some((known(*id)?, *way)))
                .collect(),
            plates: self
                .plates
                .iter()
                .filter_map(|(id, plate)| Some((known(*id)?, *plate)))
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

    /// 是不是名叫 `name` 的部件，朝哪边都算。
    #[must_use]
    pub fn is(&self, id: BlockId, name: &str) -> bool {
        self.parts.get(&id).is_some_and(|n| *n == name)
    }

    /// 是不是天然地形。
    pub(crate) fn wild(&self, id: BlockId) -> bool {
        self.wild.get(id.0 as usize).copied().unwrap_or(true)
    }

    /// 门、火把这类要靠着哪一侧的邻格；自己站得住的返回 `None`。
    pub(crate) fn leans(&self, id: BlockId) -> Option<[i32; 3]> {
        self.leans.get(id.0 as usize).copied().flatten()
    }

    /// 核心朝着哪边开。椅背在放它的人那一侧，所以是放下时人看的方向。
    #[must_use]
    pub fn ahead(&self, core: BlockId) -> Heading {
        self.ahead.get(&core).copied().unwrap_or_default()
    }

    /// 跟着载具转过直角以后的方块，楼梯和座椅的朝向才对得上。
    pub(crate) fn turned(&self, id: BlockId, by: Heading) -> BlockId {
        self.turned
            .get(&id)
            .map_or(id, |all| all[usize::from(by.code())])
    }
}
