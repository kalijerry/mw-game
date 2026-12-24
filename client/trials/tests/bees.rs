//! 蜂场起步场景：五种野蜂巢和木蜂箱都摆上了。

mod served;

use mw_world::coord;
use served::Served;

#[test]
fn the_bee_trial_has_five_nests_and_a_hive() {
    let trial = Served::trial("bees");
    let [fx, fy, fz] = trial.spawn();
    let seen = trial.stage(move |s| {
        let mut seen = std::collections::BTreeSet::new();
        for x in -6..=6 {
            for y in -2..=2 {
                for z in -6..=6 {
                    let at = [fx + coord(x), fy + coord(y), fz + coord(z)];
                    let name = s.block(at).unwrap();
                    if let Some(name) = name {
                        if name.starts_with("base:wild_hive_") || name == "base:apiary_wood" {
                            seen.insert(name);
                        }
                    }
                }
            }
        }
        seen
    });
    assert_eq!(seen.len(), 6, "{seen:?}");
}
