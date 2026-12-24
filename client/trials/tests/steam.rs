//! 蒸汽供电场景进场后：锅炉出汽、蒸汽机发电、粉碎机持续在干活。

mod served;

use served::{at, Served};

#[test]
fn the_boiler_keeps_the_crushers_grinding() {
    let trial = Served::trial("steam");
    let mill = at(0, 1, -8);
    trial.frames(30);
    assert_eq!(trial.machine_status(mill), "运行中");
    trial.frames(1_800);
    assert_eq!(trial.machine_status(mill), "运行中");
}
