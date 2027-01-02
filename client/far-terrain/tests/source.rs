//! 维度派生、定制来源和瓦片分区均只依赖生成记录。
use mw_far_terrain::{FarKey, FarSource, FarSources, FarTerrain};
use mw_world::Coord;
use mw_worldgen::dimension::{derive_seed, DimensionId};
use mw_worldgen::versioning::GeneratorPin;
use std::sync::Arc;

struct Shelf(u8);

impl FarSource for Shelf {
    fn sea(&self) -> Coord {
        self.0.into()
    }

    fn aerial_step(&self, x: Coord, z: Coord, step: Coord) -> [u8; 4] {
        [
            self.0,
            x.div_euclid(step) as u8,
            z.div_euclid(step) as u8,
            0,
        ]
    }

    fn definition_digest(&self) -> Option<u64> {
        Some(self.0.into())
    }
}

#[test]
fn explicit_sources_and_cache_keys_follow_dimensions() {
    let mut routes = FarSources::default();
    let main = DimensionId::main();
    let cave = DimensionId::parse("base:cave").unwrap();
    let island = DimensionId::parse("base:outer_island").unwrap();
    let pin = GeneratorPin::new(2, "standard").unwrap();
    let seed = 739;
    assert_eq!(FarKey::natural(seed, &main, &pin), Some((seed, 2, false)));
    assert_eq!(
        FarKey::natural(seed, &island, &pin),
        Some((derive_seed(seed, &island), 2, false))
    );
    let terrain = Arc::new(FarTerrain::new(seed, false, 2).unwrap());
    routes.bind(seed, &main, &pin, terrain.clone());
    assert!(routes.resolve(&island).is_none());
    let custom = GeneratorPin::new(3, "shelf").unwrap();
    assert!(FarKey::natural(seed, &cave, &custom).is_none());
    routes.bind(seed, &cave, &custom, Arc::new(Shelf(12)));
    routes.bind(seed, &island, &custom, Arc::new(Shelf(75)));

    let (main_key, surface) = routes.resolve(&main).unwrap();
    let (cave_key, inside) = routes.resolve(&cave).unwrap();
    let (island_key, outside) = routes.resolve(&island).unwrap();
    assert_ne!(main_key, cave_key);
    assert_ne!(island_key, cave_key);
    assert_eq!(island_key.seed, derive_seed(seed, &island));
    assert_eq!(island_key.digest, Some(75));
    assert_eq!(inside.sea(), 12);
    for step in [1, 8, 64, 1024] {
        let x = (1 << 35) + step;
        let z = -(1 << 38) - 1;
        assert_eq!(
            surface.aerial_step(x, z, step),
            terrain.aerial_step(x, z, step)
        );
        assert_eq!(inside.aerial_step(x, z, step), [12, 1, 255, 0]);
        assert_eq!(outside.aerial_step(x, z, step), [75, 1, 255, 0]);
    }

    let old = island_key.clone();
    routes.bind(seed, &island, &custom, Arc::new(Shelf(43)));
    let (new, changed) = routes.resolve(&island).unwrap();
    assert_ne!(&old, new);
    assert_eq!(changed.sea(), 43);
    assert_eq!(outside.sea(), 75);
}
