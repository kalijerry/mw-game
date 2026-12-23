//! 自动注谐场景进场后：机械臂取料、摆料、启动，注谐台做出共振晶。

mod served;

use served::{at, Served};

#[test]
fn the_arm_makes_a_resonance_crystal_unattended() {
    let trial = Served::trial("infusion");
    let table = at(0, 1, -6);
    let arm = at(1, 1, -6);
    let made =
        || {
            trial.page(table).actions.iter().any(|a| {
                a.key.contains("resonance_crystal") && mw_play::parse_take(&a.key).is_some()
            })
        };
    for _ in 0..600 {
        trial.frames(5);
        if made() {
            break;
        }
    }
    let (t, a) = (trial.page(table).rows, trial.page(arm).rows);
    assert!(made(), "台：{t:?} 臂：{a:?}");
}
