//! 建筑连接组件（栅栏连臂、栅栏门接收组、石墙、金属栏杆、三轴铁链）登记与编号稳定性测试。

use mw_sandbox::blocks::register_basic_blocks;
use mw_sandbox::construction::register_construction_blocks;
use mw_world::{
    BlockDef, BlockId, BlockRegistry, Registry, Shape, StateKind, BARS_GROUP, FENCE_GROUP,
    WALL_GROUP,
};

#[test]
fn connectors_register_after_existing_blocks_without_shifting_ids() {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let basic = register_basic_blocks(&mut reg).unwrap();
    assert_eq!(basic.len(), 15);
    assert_eq!(basic[0], BlockId(2));

    let added = register_construction_blocks(&mut reg).unwrap();
    assert!(!added.is_empty());

    let fence = reg.lookup("base:fence_wood").unwrap();
    match &reg.def(fence).unwrap().shape {
        Shape::Parts(p) => assert_eq!(p.arms().unwrap().group, FENCE_GROUP),
        other => panic!("栅栏应为自动连体形状，实际 {other:?}"),
    }

    let gate = reg.lookup("base:fence_gate_wood").unwrap();
    let gate_open = reg.lookup("base:fence_gate_wood_open").unwrap();
    for g in [gate, gate_open] {
        let mask = reg.def(g).unwrap().link_groups;
        assert_ne!(mask & (1 << FENCE_GROUP), 0);
        assert_ne!(mask & (1 << WALL_GROUP), 0);
    }

    let wall = reg.lookup("base:stone_wall").unwrap();
    match &reg.def(wall).unwrap().shape {
        Shape::Parts(p) => assert_eq!(p.arms().unwrap().group, WALL_GROUP),
        other => panic!("石墙应为自动连体形状，实际 {other:?}"),
    }

    let bars = reg.lookup("base:iron_bars").unwrap();
    match &reg.def(bars).unwrap().shape {
        Shape::Parts(p) => assert_eq!(p.arms().unwrap().group, BARS_GROUP),
        other => panic!("铁栏杆应为自动连体形状，实际 {other:?}"),
    }

    let chain = reg.lookup("base:chain").unwrap();
    assert_eq!(reg.state(chain).unwrap().kind, StateKind::Axis);
    assert!(reg.lookup("base:chain:x").is_some());
    assert!(reg.lookup("base:chain:z").is_some());
    assert_ne!(
        reg.collision_boxes(chain),
        reg.collision_boxes(reg.lookup("base:chain:x").unwrap())
    );
}
