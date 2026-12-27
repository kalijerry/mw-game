//! 打靶、装阱、断电排空和存读档。

use mw_antimatter::TrapSize;
use mw_mod_antimatter::{AntimatterSite, Cell, Utilities};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry, WorldEvent, AIR};

const NAMES: [(&str, Cell); 3] = [
    ("target", Cell::Target),
    ("trap", Cell::Trap(TrapSize::Small)),
    ("power", Cell::Power),
];

struct Lab;

impl Utilities for Lab {
    fn beam(&self, _: BlockPos) -> Option<u32> {
        Some(1_000)
    }
    fn cold(&self, _: BlockPos) -> bool {
        true
    }
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    for (name, _) in NAMES {
        reg.register(BlockDef::solid(&format!("base:{name}"), 0))
            .unwrap();
    }
    reg
}

fn set(site: &mut AntimatterSite, reg: &Registry, x: i32, name: Option<&str>) {
    let new = name.map_or(AIR, |n| reg.lookup(&format!("base:{n}")).unwrap());
    site.apply(&[WorldEvent::BlockChanged {
        pos: at(x),
        old: AIR,
        new,
    }]);
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x.into(), 0, 0)
}

#[test]
fn stock_builds_up_and_is_drained_when_power_is_gone() {
    let reg = registry();
    let mut site = AntimatterSite::new(&reg, &NAMES);
    set(&mut site, &reg, 0, Some("target"));
    set(&mut site, &reg, 2, Some("trap"));
    set(&mut site, &reg, 3, Some("power"));
    for _ in 0..2_400 {
        site.advance(500, &Lab);
    }
    assert_eq!(site.trap(at(2)).unwrap().stored, 2);

    let mut copy = AntimatterSite::new(&reg, &NAMES);
    copy.load(&site.save()).unwrap();
    assert_eq!(copy.save(), site.save());

    set(&mut site, &reg, 3, None);
    site.advance(59_000, &Lab);
    assert_eq!(site.trap(at(2)).unwrap().stored, 2);
    site.advance(1_000, &Lab);
    assert_eq!(site.trap(at(2)).unwrap().stored, 0);
    assert_eq!(site.dumped(), 2);
}

#[test]
fn without_a_trap_in_reach_the_product_is_lost() {
    let reg = registry();
    let mut site = AntimatterSite::new(&reg, &NAMES);
    set(&mut site, &reg, 0, Some("target"));
    set(&mut site, &reg, 5, Some("trap"));
    site.advance(600_000, &Lab);
    assert_eq!(site.trap(at(5)).unwrap().stored, 0);
    assert_eq!(site.dumped(), 1);
}
