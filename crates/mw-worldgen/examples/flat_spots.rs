use mw_world::Registry;
use mw_worldgen::{climate::Biome, Palette, WorldGen};
fn main() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let g = WorldGen::standard(2026, p);
    let mut found = Vec::new();
    for x in (-3000..3000).step_by(50) {
        for z in (-3000..3000).step_by(50) {
            let b = g.climate.biome(2026, x, z);
            if !matches!(b, Biome::Meadow | Biome::FlowerPlain) { continue; }
            let (mut lo, mut hi, mut same) = (i64::MAX, i64::MIN, 0);
            for dx in (-60..=60).step_by(12) { for dz in (-60..=60).step_by(12) {
                let h = i64::from(g.height.surface(2026, x + dx, z + dz));
                lo = lo.min(h); hi = hi.max(h);
                same += i32::from(g.climate.biome(2026, x + dx, z + dz) == b);
            }}
            if lo > 66 { found.push((hi - lo, x, z, lo, same, format!("{b:?}"))); }
        }
    }
    found.sort();
    for f in found.iter().take(14) { println!("{f:?}"); }
}
