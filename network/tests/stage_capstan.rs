//! 畜力转盘接在服务端上：旁边站着奶畜，挨着的水力石磨才出粉。

use mw_network::authority::{
    create_world_with, AuthorityConfig, AuthorityGrants, AuthorityService, NewWorldSpec,
};
use mw_world::{ChunkPos, Coord};

/// 走完之后石磨里的铁粉件数。
fn dust(with_animal: bool) -> u32 {
    let dir = tempfile::tempdir().unwrap();
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(1)
    };
    let spawn = create_world_with(dir.path(), &spec).expect("world");
    let y = spawn[1] as Coord + 1;
    let grants = AuthorityGrants::for_owner(&[7; 32], "stage", [ChunkPos::new(0, 0, 0)].into())
        .expect("grants");
    let service =
        AuthorityService::open(AuthorityConfig::from_saved(dir.path(), grants)).expect("open");
    let got = service
        .stage(move |scene| {
            let mill = [3 as Coord, y, -9];
            scene.put([2, y, -9], "animal_capstan")?;
            scene.put(mill, "water_mill")?;
            if with_animal {
                scene.summon("base:animal_dairy", [2_500, y * 1_000, -10_500])?;
            }
            scene.feed(mill, "iron_ore", 8)?;
            scene.beats(100)?;
            let at = mw_world::BlockPos::new(mill[0], mill[1], mill[2]);
            let industry = &mut scene.factory()?.industry;
            let dust = industry.items().id("iron_dust").expect("铁粉");
            let made = industry.read_machine(at, |mill| mill.output.count(dust.0));
            Ok(made.expect("石磨"))
        })
        .expect("stage");
    service.close();
    got
}

#[test]
fn an_animal_beside_the_capstan_turns_the_mill() {
    assert_eq!(dust(false), 0);
    assert!(dust(true) > 0);
}
