//! 三个外域都生成得出自己的主矿和特产植物。

use mw_coord::coord;
use mw_voyage::capsule::SHIPS;
use mw_voyage::nearest_ore;
use mw_world::{ChunkPos, Registry};
use mw_worldgen::palette_ore::ExtendedOres;
use mw_worldgen::Palette;

fn palette() -> Palette {
    let mut reg = Registry::new();
    let base = Palette::register(&mut reg).unwrap();
    let ext = ExtendedOres::register_missing(&mut reg).unwrap();
    base.with_extended_ores(ext)
}

#[test]
fn every_destination_has_its_ore_and_plants() {
    let p = palette();
    let plants: [&[&str]; 3] = [
        &["specialty_near_spore_bloom", "specialty_near_rime_flower"],
        &["specialty_far_ash_cap", "specialty_far_slag_bloom"],
        &["specialty_deep_glow_lichen"],
    ];
    for (ship, plants) in SHIPS.iter().zip(plants) {
        let gen = (ship.world)(7, p.clone()).unwrap();
        let ore_name = ship.ore.unwrap();
        let ore = p
            .outer
            .block(ore_name)
            .or_else(|| p.extended_ores.get(ore_name))
            .unwrap();
        let (x, z) = nearest_ore(&gen, ore_name, 0, 0, 512).expect("512 格内有主矿");
        let mut ores = 0;
        let mut seen = vec![0; plants.len()];
        for cx in -4..=4 {
            for cz in -4..=4 {
                for y in 0..8 {
                    let at =
                        ChunkPos::new(coord((x >> 4) as i32 + cx), y, coord((z >> 4) as i32 + cz));
                    for (_, b) in gen.chunk(at).iter() {
                        ores += usize::from(b == ore);
                        for (i, name) in plants.iter().enumerate() {
                            seen[i] += usize::from(Some(b) == p.outer.block(name));
                        }
                    }
                }
            }
        }
        assert!(ores > 50, "{} {ores}", ship.region);
        assert!(seen.iter().all(|&n| n > 0), "{} {seen:?}", ship.region);
    }
}
