//! 一辆载具停在另一辆的甲板上：缓加速跟着走，急加速打滑，匀速的甲板靠摩擦把它带到同速。
mod common;
use common::{at, slab, Land, DT};
use mw_motion::Pose;
use mw_vehicle::{Cell, CraftId, Tune, World};

/// 甲板往 x 正方向按 `accel` 加速，起步时已经有 `speed`。
struct Rig {
    world: World,
    deck: CraftId,
    load: CraftId,
    pose: Pose,
    accel: f64,
}

impl Rig {
    fn new(speed: f64, accel: f64) -> Self {
        let tune = Tune {
            gravity: 10.0,
            air: 0.0,
            ..Tune::default()
        };
        let mut world = World::new(DT, tune);
        let plate = slab([60, 1, 7], Cell::block(1_000.0, 1e9));
        let mut pose = at(0.0, 20.0, 0.0);
        let deck = world.add(plate, &pose).unwrap();
        let cargo = slab([3, 1, 3], Cell::block(1.0, 1e9));
        let load = world.add(cargo, &at(28.0, 21.0, 2.0)).unwrap();
        pose.velocity[0] = 0.0;
        let mut rig = Self {
            world,
            deck,
            load,
            pose,
            accel: 0.0,
        };
        // 先静静压实，再开动。
        rig.run(0.5);
        (rig.pose.velocity[0], rig.accel) = (speed, accel);
        rig
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / f64::from(DT)).round() as usize {
            self.world.set_pose(self.deck, &self.pose).unwrap();
            self.world.step(&Land::sky());
            self.pose.at[0] += self.pose.velocity[0] * f64::from(DT);
            self.pose.velocity[0] += self.accel * f64::from(DT);
        }
    }

    /// 货相对甲板的位置和速度。
    fn slip(&self) -> [f64; 2] {
        let p = self.world.pose(self.load).unwrap();
        assert!((p.at[1] - 21.0).abs() < 0.1, "离开了甲板：{:?}", p.at);
        [
            p.at[0] - self.pose.at[0] - 28.0,
            p.velocity[0] - self.pose.velocity[0],
        ]
    }
}

#[test]
fn a_parked_craft_holds_under_gentle_acceleration_and_slips_under_hard() {
    let mut gentle = Rig::new(0.0, 4.0);
    gentle.run(2.0);
    let [moved, _] = gentle.slip();
    assert!(moved.abs() < 0.3, "该跟住，滑了 {moved}");
    let mut hard = Rig::new(0.0, 8.0);
    hard.run(2.0);
    let [moved, speed] = hard.slip();
    // 摩擦最多给每秒 5 格的加速，差的 3 格全成了打滑。
    assert!((moved + 6.0).abs() < 0.6, "滑了 {moved}");
    assert!((speed + 6.0).abs() < 0.6, "慢了 {speed}");
}

#[test]
fn a_steady_deck_brings_the_craft_up_to_speed() {
    let mut rig = Rig::new(10.0, 0.0);
    rig.run(0.1);
    let [_, early] = rig.slip();
    assert!((early + 9.5).abs() < 0.4, "一上来就被带走：{early}");
    rig.run(2.4);
    let [moved, late] = rig.slip();
    assert!(late.abs() < 0.05, "没跟上：{late}");
    assert!((moved + 10.0).abs() < 1.0, "滑了 {moved}");
}
