//! 远景窗口避开本世界实际村址，纯基础地表从概览到近景都只取岩土和水。
use mw_far_terrain::FarTerrain;
use mw_world::Registry;
use mw_worldgen::{
    landscape::{self, SurfaceMode},
    Palette, WorldGen,
};

#[test]
fn cleared_ground_respects_the_saved_settlement_switch() {
    let mut def = landscape::builtin();
    let reg = &mut Registry::new();
    let palette = Palette::register(reg).unwrap();
    let world = WorldGen::mountains(42, palette, &def).unwrap();
    let min = [-2048, -2048];
    let max = [2048, 2048];
    let sites = mw_hamlet::sites_in(42, &*world.height, min, max);
    assert!(!sites.is_empty());
    for mode in [SurfaceMode::Classic, SurfaceMode::Smooth] {
        def.surface_mode = mode;
        let far = FarTerrain::mountains(42, 1, &def).unwrap();
        let window = far.hamlet_clearings(min, max);
        for site in &sites {
            assert_eq!(window.ground_at(site.x, site.z), Some(site.y));
            assert!(window.touches(site.x, site.z, 4));
        }
    }
    def.settlements = false;
    let legacy = FarTerrain::mountains(42, 1, &def).unwrap();
    let window = legacy.hamlet_clearings(min, max);
    assert!(sites.iter().all(|s| !window.touches(s.x, s.z, 4)));
    assert_eq!(legacy.cached_regions(), 0);
}

#[test]
fn basic_overview_has_no_grass_sand_or_snow() {
    let mut def = landscape::builtin();
    def.surface_mode = SurfaceMode::Basic;
    let far = FarTerrain::mountains(42, 1, &def).unwrap();
    for step in [128, 16, 1] {
        for x in (-8192..4096).step_by(128) {
            let s = far.land_sample(x, 0, step).unwrap();
            assert!(matches!(s.cover, "base:stone" | "base:dirt" | "base:water"));
        }
    }
}
