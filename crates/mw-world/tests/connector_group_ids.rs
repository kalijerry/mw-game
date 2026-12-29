//! 自动连体建筑组件组号防冲突回归测试：确保不与既有信号线（24..=27）、直传轴（28）、
//! 铁轨（29）、管线与库网（0..=9）、低温管（23）冲突，且独立玻璃板自动连向整块玻璃。

use std::sync::Arc;

use mw_world::*;

#[test]
fn connector_groups_avoid_reserved_signal_and_rail_bits() {
    assert!((10..=22).contains(&BARS_GROUP), "BARS_GROUP={BARS_GROUP}");
    assert!((10..=22).contains(&WALL_GROUP), "WALL_GROUP={WALL_GROUP}");
    assert_ne!(BARS_GROUP, WALL_GROUP);
    assert_eq!(FENCE_GROUP, 30);
    assert_eq!(PANE_GROUP, 31);

    let mut reg = Registry::new();
    let bars = reg
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(bars_shape([1; 6]))),
            ..BlockDef::solid("base:iron_bars", 1)
        })
        .unwrap();
    let wall = reg
        .register(BlockDef {
            opaque: false,
            shape: Shape::Parts(Arc::new(wall_shape([2; 6]))),
            ..BlockDef::solid("base:stone_wall", 2)
        })
        .unwrap();
    let pane = reg
        .register(BlockDef {
            opaque: false,
            translucent: true,
            shape: Shape::Parts(Arc::new(pane_shape([3; 6]))),
            ..BlockDef::solid("base:glass_pane", 3)
        })
        .unwrap();
    let signal_or_rail = reg
        .register(BlockDef {
            opaque: false,
            link_groups: (1 << 27) | (1 << 29),
            ..BlockDef::solid("base:signal_lamp", 4)
        })
        .unwrap();
    let glass = reg
        .register(BlockDef {
            opaque: false,
            translucent: true,
            link_groups: 1 << PANE_GROUP,
            ..BlockDef::solid("base:glass", 5)
        })
        .unwrap();

    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let c = BlockPos::new(5, 5, 5);
    w.set_block(c, bars);
    w.set_block(c.offset([1, 0, 0]), signal_or_rail);
    assert_eq!(
        connection_mask(&w, &reg, c),
        0,
        "铁栏杆不得误连信号接收位(27)或铁轨位(29)"
    );
    w.set_block(c, wall);
    assert_eq!(connection_mask(&w, &reg, c), 0, "石墙不得误连铁轨位(29)");

    w.set_block(c, pane);
    w.set_block(c.offset([1, 0, 0]), glass);
    assert_eq!(connection_mask(&w, &reg, c), 0b00_0001);
}
