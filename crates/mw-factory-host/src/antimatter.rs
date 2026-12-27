//! 反物质在工厂运行态里的接线：打靶点吃束流，磁阱吃配电柜和深冷，读数和存档。

use mw_antimatter::{TrapSize, Use};
use mw_mod_antimatter::{AntimatterSite, Cell, DockView, TrapView, Utilities};
use mw_world::{BlockPos, BlockRegistry};

use crate::FactoryState;

/// 反物质用的方块，不带 `base:`。
const BLOCKS: [(&str, Cell); 5] = [
    ("antimatter_target", Cell::Target),
    ("antimatter_trap_small", Cell::Trap(TrapSize::Small)),
    ("antimatter_trap_large", Cell::Trap(TrapSize::Large)),
    ("antimatter_dock", Cell::Dock),
    ("plant_power", Cell::Power),
];

pub(crate) fn site(blocks: &dyn BlockRegistry) -> AntimatterSite {
    AntimatterSite::new(blocks, &BLOCKS)
}

struct Wired<'a> {
    beams: &'a crate::beam::BeamLines,
    cold: &'a mw_mod_cold::ColdSite,
}

impl Utilities for Wired<'_> {
    fn beam(&self, target: BlockPos) -> Option<u32> {
        self.beams.rate(target)
    }

    fn cold(&self, trap: BlockPos) -> bool {
        self.cold.cryo(&[trap]) == [true]
    }
}

impl FactoryState {
    /// 工厂推进前：告诉熄着的恒星熔炉旁边有没有够点火的反物质。
    pub(crate) fn prime_antimatter_uses(&mut self) {
        let traps = &self.antimatter;
        let cost = Use::FusionIgnition.cost();
        self.star_forges.prime(|at| traps.has_near(at, cost));
    }

    /// 工厂推进后：扣掉点火实际用掉的反物质。
    fn settle_antimatter_uses(&mut self) {
        for at in self.star_forges.take_sparked() {
            self.antimatter.take_near(at, Use::FusionIgnition.cost());
        }
    }

    /// 从 `user` 旁边的磁阱给货舱取一份推进剂；不够返回 `false`。
    pub fn take_freight_propellant(&mut self, user: BlockPos) -> bool {
        self.antimatter.take_near(user, Use::Freight.cost())
    }

    pub(crate) fn advance_antimatter(&mut self, millis: u64) {
        self.settle_antimatter_uses();
        let world = Wired {
            beams: &self.beams,
            cold: &self.cold,
        };
        self.antimatter.advance(millis, &world);
    }

    /// `pos` 是磁阱时它的存量和后备电；否则为 `None`。
    pub fn antimatter_trap(&self, pos: BlockPos) -> Option<TrapView> {
        self.antimatter.trap(pos)
    }

    /// `pos` 是转运台时它手里的瓶；否则为 `None`。
    pub fn antimatter_dock(&self, pos: BlockPos) -> Option<DockView> {
        self.antimatter.dock(pos)
    }
}
