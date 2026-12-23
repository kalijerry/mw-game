//! `/ring` 的现成大环铺了什么：两面的路、翻过边缘的横路、内侧的路灯，边缘不长东西。

use mw_forge_ring::{decorate, pave_shape};
use mw_ring::RingShape;
use mw_space_store::{Space, Wrap};
use mw_world::{coord, BlockDef, BlockPos, BlockRegistry, Registry, AIR};

#[test]
fn the_ready_made_ring_is_furnished() {
    let mut registry = Registry::new();
    for name in [
        "base:grass",
        "base:dirt",
        "base:stone",
        "base:deco_stone_brick",
        "base:deco_lamp",
        "base:fence_wood",
    ] {
        registry.register(BlockDef::solid(name, 0)).unwrap();
    }
    let id = |n: &str| registry.lookup(n).unwrap();
    let shape = RingShape::standard();
    assert_eq!(shape.along(), 4096);
    let wrap = Wrap::new(shape.along(), shape.around()).unwrap();
    let mut space = Space::looped(wrap);
    let skin = ["base:grass", "base:dirt", "base:stone"].map(id);
    pave_shape(&mut space, shape, skin);
    decorate(&mut space, &registry);

    for ([u, h, s], name) in [
        ([200, -1, 10], "base:deco_stone_brick"),
        ([200, -1, 50], "base:deco_stone_brick"),
        ([80, -1, 30], "base:deco_stone_brick"),
        ([10, 3, 7], "base:deco_lamp"),
    ] {
        let at = BlockPos::new(u, h, s);
        assert_eq!(space.get(at), id(name), "{name}");
    }
    // 边缘只能走，上面不长东西。
    let rim = (0..shape.along() as i32).map(|u| space.get(BlockPos::new(coord(u), 0, 30)));
    assert!(rim.into_iter().all(|b| b == AIR));
}
