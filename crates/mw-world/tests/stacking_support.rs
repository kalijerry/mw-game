//! 叠长植物：下面是同种方块也算有支撑，其余需要支撑的方块不受影响。
use mw_world::support::holds;
use mw_world::{BlockDef, BlockRegistry, Registry};

fn plant(name: &str, stacks: bool) -> BlockDef {
    let mut def = BlockDef::solid(name, 0);
    def.solid = false;
    def.needs_support = true;
    def.stacks = stacks;
    def
}

#[test]
fn only_stacking_plants_stand_on_themselves() {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("t:stone", 0)).unwrap();
    let kelp = reg.register(plant("t:kelp", true)).unwrap();
    let flower = reg.register(plant("t:flower", false)).unwrap();
    assert!(holds(&reg, kelp, stone));
    assert!(holds(&reg, kelp, kelp));
    assert!(!holds(&reg, kelp, flower));
    assert!(!holds(&reg, flower, flower));
    assert!(!holds(&reg, flower, kelp));
}
