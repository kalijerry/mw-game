use crate::decor::Flora;
use crate::guarantee::GuaranteePreset;
use crate::{new_world, restore_world, Palette, SpawnPreset};
use mw_world::{BlockPos, Coord, Registry};

#[test]
fn every_new_world_has_berry_fiber_and_resin_beside_spawn() {
    let palette = Palette::register(&mut Registry::new()).unwrap();
    let preset = GuaranteePreset {
        starter_flora: true,
        ..GuaranteePreset::default()
    };
    for seed in 1..=6 {
        let w = new_world(seed, palette.clone(), &SpawnPreset::default(), &preset).unwrap();
        let again = restore_world(seed, palette.clone(), w.overrides.clone());
        let want = [
            w.gen.palette.decor.flora(Flora::BerryBush),
            w.gen.palette.decor.flora(Flora::FiberGrass),
            w.gen.palette.land.log_resin,
        ];
        for (o, block) in w.overrides.iter().filter(|o| o.specialty >= 2000).zip(want) {
            assert!((o.x - w.spawn.x as i64).abs() < 64 && (o.z - w.spawn.z as i64).abs() < 64);
            let y = w.gen.height.surface(seed, o.x, o.z);
            let found = (y + 1..=y + 3).any(|y| {
                let at = BlockPos::new(o.x as Coord, y as Coord, o.z as Coord);
                let (chunk, local) = (at.chunk(), at.local());
                let got = again.chunk(chunk).get(local);
                got == block && w.gen.chunk(chunk).get(local) == block
            });
            assert!(found, "种子 {seed}：{} 处缺植物", o.specialty);
        }
    }
}
