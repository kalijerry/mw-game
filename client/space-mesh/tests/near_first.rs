//! 大环网格分几帧建：脚下的先出来，没建完就换档也不让身边空着。
use mw_ring::{Flat, RingShape};
use mw_space_mesh::RingMesher;
use mw_space_store::{Spaces, Wrap};
use mw_world::{BlockDef, BlockId, BlockPos, Registry};

const SKIN: BlockId = BlockId(1);
/// 看的人在沿环这么远处，离从头建起的那一端最远。
const FEET: f64 = 240.0;

fn ring() -> (RingMesher, Registry) {
    let mut r = Registry::new();
    r.register(BlockDef::solid("test:skin", 1)).unwrap();
    let mut spaces = Spaces::default();
    let key = spaces.create(Wrap::new(480, 80));
    let space = spaces.get_mut(key).unwrap();
    for u in 0..480 {
        for s in 0..80 {
            space.set(BlockPos::new(u, -1, s), SKIN);
        }
    }
    let shape = RingShape::legacy();
    let mut mesher = RingMesher::new(shape, &space.cells(), SKIN, &r);
    mesher.focus(FEET);
    (mesher, r)
}

/// 新网格离脚下最远几格（量网格所在区块的中心）。
fn farthest(mesher: &mut RingMesher, r: &Registry, level: usize) -> f64 {
    let shape = RingShape::legacy();
    let feet = shape.to_world(Flat {
        u: FEET,
        h: 0.0,
        s: 0.0,
    });
    let update = mesher.step(level, 16, r, &|t| t as u16);
    assert!(!update.meshes.is_empty(), "第一步就该有网格");
    let away = |key: [i64; 3]| {
        let centre = key.map(|v| (v * 16 + 8) as f64);
        (centre[0] - feet[0]).hypot(centre[1] - feet[1])
    };
    update
        .meshes
        .iter()
        .map(|m| away(m.key))
        .fold(0.0, f64::max)
}

#[test]
fn the_deck_around_the_viewer_is_built_first() {
    let (mut mesher, r) = ring();
    assert!(farthest(&mut mesher, &r, 0) < 64.0);
}

#[test]
fn switching_level_before_the_first_one_is_done_shows_the_near_part_at_once() {
    let (mut mesher, r) = ring();
    // 远看时开的头还没建完，人就到了跟前。
    farthest(&mut mesher, &r, 2);
    assert!(farthest(&mut mesher, &r, 0) < 64.0);
}
