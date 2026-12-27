//! 反物质的用处：给熄着的熔星炉点火，不烧点火燃料。

use mw_antimatter::{TrapSize, Use};
use mw_factory_host::FactoryState;
use mw_mod_antimatter::{AntimatterSite, Cell, Utilities};
use mw_mod_logistics::site::Containers;
use mw_mod_structure::{star_forge_blueprint, Slot};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World, WorldEvent, AIR};
use std::collections::BTreeSet;

mod support;
use support::registry;

const O: BlockPos = BlockPos::new(8, 4, 8);
/// 熔星炉控制器旁的磁阱。
const TRAP: BlockPos = BlockPos::new(8, 4, 6);

struct Feed;

impl Utilities for Feed {
    fn beam(&self, _: BlockPos) -> Option<u32> {
        Some(1_000)
    }
    fn cold(&self, _: BlockPos) -> bool {
        true
    }
}

/// 一只装着 `units` 份的磁阱的存档：另起一个站点打靶攒出来。
fn charged(units: u64) -> Vec<u8> {
    let names = [
        ("target", Cell::Target),
        ("trap", Cell::Trap(TrapSize::Small)),
        ("power", Cell::Power),
    ];
    let mut reg = Registry::new();
    let mut site_blocks = Vec::new();
    for (name, _) in names {
        let def = BlockDef::solid(&format!("base:{name}"), 0);
        site_blocks.push(reg.register(def).unwrap());
    }
    let mut site = AntimatterSite::new(&reg, &names);
    let places = [TRAP.offset([0, 0, -2]), TRAP, TRAP.offset([1, 0, 0])];
    for (pos, new) in places.into_iter().zip(site_blocks) {
        site.apply(&[WorldEvent::BlockChanged { pos, old: AIR, new }]);
    }
    while site.trap(TRAP).unwrap().stored < units {
        site.advance(1_000, &Feed);
    }
    site.save()
}

/// 整机带一个熔炼舱。
fn forge() -> FactoryState {
    let reg = registry();
    let forge = star_forge_blueprint(&reg).unwrap();
    let mut cells = vec![(O, forge.controllers[0])];
    cells.extend(forge.cells.iter().filter_map(|c| match &c.slot {
        Slot::Shell { allowed, optional }
        | Slot::Port {
            allowed, optional, ..
        } => (!optional).then(|| (O.offset(c.at), allowed[0])),
    }));
    let bay = reg.lookup("base:star_forge_smelt_bay").unwrap();
    let mut slots = mw_mod_structure::star_forge_parts().filter(|&(k, _)| k == "@bay");
    cells.push((O.offset(slots.next().unwrap().1), bay));
    let mut world = World::new();
    let chunks: BTreeSet<_> = cells.iter().map(|(p, _)| p.chunk()).collect();
    for chunk in chunks {
        world.insert_chunk(chunk, Chunk::filled(AIR));
    }
    world.drain_events();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut chests = Containers::new(&reg, 64);
    for &(pos, block) in &cells {
        world.set_block(pos, block);
    }
    let events = world.drain_events();
    state.on_events(&world, &events, &mut chests);
    state
}

/// 燃料口放少于点火费的燃料，熔炼舱里放矿。
fn feed(state: &mut FactoryState) {
    for (port, key, n) in [
        ("@fuel_port", "star_core_fuel", 50),
        ("@item_in", "iron_ore", 2),
    ] {
        let mut parts = mw_mod_structure::star_forge_parts().filter(|&(k, _)| k == port);
        let pos = O.offset(parts.next().unwrap().1);
        let id = state.industry.items().id(key).unwrap().0;
        let put = state
            .industry
            .shop
            .with_machine(pos, |m| m.input.insert(id, n));
        assert_eq!(put, Some(n));
    }
}

#[test]
fn a_trap_beside_the_forge_lights_it_without_the_ignition_fuel() {
    let cost = Use::FusionIgnition.cost();
    for (units, lit) in [(cost - 1, false), (cost, true)] {
        let mut state = forge();
        state.antimatter.load(&charged(units)).unwrap();
        feed(&mut state);
        for _ in 0..3 {
            state.advance(1_000).unwrap();
        }
        let reading = state.star_forges.reading(O).unwrap();
        assert_eq!(reading.lit, lit, "{units} {reading:?}");
        let left = state.antimatter_trap(TRAP).unwrap().stored;
        assert_eq!(left, if lit { 0 } else { units });
    }
}
