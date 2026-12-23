//! 平地直开：不断装入前方的新地形，车轮一步也不能悬空。
mod common;
use common::{Yard, CAR};
use mw_fleet::{Controls, Heading};

#[test]
fn wheels_keep_their_grip_while_new_ground_loads_ahead() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let car = y.launch(core, Heading::North).unwrap();
    y.run(1.0);
    let go = Controls {
        throttle: 0.9,
        steer: 0.0,
        lift: 0.0,
        brake: false,
        manned: true,
    };
    y.fleet.control(car, go);
    let from = y.fleet.pose(car).unwrap().at[2];
    let mut sink = 0.0;
    for step in 0..190 {
        y.run(0.02);
        let now = y.fleet.pose(car).unwrap().velocity[1];
        // 悬空一步就会按重力往下掉，一下少 0.33 格/秒。
        assert!(now - sink > -0.15, "第 {step} 步往下掉了：{sink} 到 {now}");
        sink = now;
    }
    let gone = from - y.fleet.pose(car).unwrap().at[2];
    assert!(gone > 48.0, "要开过好几块地形：{gone}");
}
