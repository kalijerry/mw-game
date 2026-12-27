use mw_world::{ChunkPos, Registry, AIR};
use mw_worldgen::access::{ChunkAccess, Slab};
use mw_worldgen::{realm::zone, Palette, WorldGen};

#[test]
fn six_galleries_join_but_have_distinct_resources() {
    let palette = Palette::register(&mut Registry::new()).unwrap();
    let world = WorldGen::standard(42, palette);
    for n in 1..=6 {
        let pos = ChunkPos::new(47 + n, 1, 0);
        let slab = Slab {
            pos,
            chunk: world.chunk(pos),
        };
        let x = slab.origin().0;
        let outer = &world.palette.outer;
        assert_eq!(zone([x, 25, 8]), Some(n as u8));
        assert_eq!(
            slab.get(x + 8, 24, 8),
            outer.block(&format!("realm_ground_{n}"))
        );
        assert_eq!(
            slab.get(x + 8, 25, 12),
            outer.block(&format!("specialty_realm_{n}"))
        );
        assert_eq!(slab.get(x + 8, 25, 5), outer.block("realm_gate_core"));
        for dx in 0..16 {
            assert_eq!(slab.get(x + dx, 26, 8), Some(AIR));
        }
    }
    assert_eq!(zone([864, 25, 8]), None);
}
