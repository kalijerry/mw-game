//! “整车”物品放下后能开、能下水；每种图纸都有物品且能装出来。
use super::hunger::catch_up;
use super::{creative, world, World};
use glam::DVec3;
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use std::time::Duration;

/// 场地搭在出生点上方这么高处，周围没有别的方块。
const FLOOR: i32 = 12;

/// 视距放大的台架。解构时目录写在前面，才会后删。
fn roomy() -> (tempfile::TempDir, Stepper) {
    let World { bench, dir, _tmp } = world(2026);
    bench.close(&dir).unwrap();
    let wide = StreamConfig {
        radius_h: 4,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    };
    (_tmp, Stepper::open(&dir, wide).unwrap())
}

fn say(b: &mut Stepper, line: String) {
    let seen = b.net.replies.len();
    b.command(line.clone(), |b| b.net.replies.len() > seen)
        .unwrap();
    let (ok, message) = &b.net.replies[seen];
    assert!(*ok, "{line}: {message}");
}

/// 把相对出生点的一个长方体整个填成 `block`。
fn fill(b: &mut Stepper, lo: [i32; 3], hi: [i32; 3], block: &str) {
    let (from, to) = (b.at(lo[0], lo[1], lo[2]), b.at(hi[0], hi[1], hi[2]));
    say(b, format!("/edit pos1 {} {} {}", from.x, from.y, from.z));
    say(b, format!("/edit pos2 {} {} {}", to.x, to.y, to.z));
    say(b, format!("/edit set {block}"));
    let id = b.block_id(block);
    b.beats_until("填好", 200, |b| {
        b.game.block(from) == Some(id) && b.game.block(to) == Some(id)
    })
    .unwrap();
}

/// 传送到相对出生点的一点。
fn stand(b: &mut Stepper, rel: [f64; 3]) {
    let o = b.at(0, 0, 0);
    let to = DVec3::new(o.x as f64, o.y as f64, o.z as f64) + DVec3::from_array(rel);
    b.command(format!("/tp {} {} {}", to.x, to.y, to.z), |b| {
        b.game.player().body.pos.distance(to) < 1.5
    })
    .unwrap();
}

/// 拿着 `what` 的整车对准 `at` 右键一次，等它出来、扣掉一件。
fn use_kit(b: &mut Stepper, what: &str, at: [f32; 3]) {
    let item = mw_vehicle_plan::item_of(what);
    b.hold(&item, 1).unwrap();
    b.aim(at);
    b.click().unwrap();
    b.beats_until("车出来", 100, |b| b.game.vehicles().len() == 1)
        .unwrap();
    b.until("扣掉一件", |b| b.count(&item) == 0).unwrap();
}

/// 坐上去踩油门走 `ticks` 拍，返回开之前和之后的位置。
fn drive(b: &mut Stepper, ticks: usize) -> ([f64; 3], [f64; 3]) {
    let key = b.game.vehicles()[0];
    catch_up(b);
    let start = b.game.vehicle_pose(key).unwrap().at;
    assert!(b.game.drive_vehicle(key));
    for _ in 0..ticks {
        let movement = MoveInput {
            forward: 1.0,
            ..Default::default()
        };
        b.frame(FrameInput {
            movement,
            ..Default::default()
        });
        b.net.tick().unwrap();
        std::thread::sleep(Duration::from_millis(48));
    }
    catch_up(b);
    (start, b.game.vehicle_pose(key).unwrap().at)
}

#[test]
fn a_kit_becomes_a_car_you_can_drive() {
    let (_tmp, mut b) = roomy();
    fill(&mut b, [-8, FLOOR, -30], [8, FLOOR, 4], "base:stone");
    stand(&mut b, [0.5, f64::from(FLOOR + 1), 0.5]);
    use_kit(&mut b, "truck", [0.5, (FLOOR + 1) as f32, -1.5]);
    b.beats(20).unwrap();
    let floor = b.at(0, FLOOR, 0).y as f64;
    let (start, now) = drive(&mut b, 30);
    assert!(
        (0.0..1.2).contains(&(start[1] - (floor + 3.0))),
        "{start:?}"
    );
    assert!(now[2] < start[2] - 2.0, "没往前开：{now:?}");
}

#[test]
fn a_boat_kit_is_launched_from_the_quay_and_sails() {
    /// 水深四格，池面和岸一样高。
    const TOP: i32 = FLOOR + 4;
    let (_tmp, mut b) = roomy();
    fill(&mut b, [-14, FLOOR, -30], [14, TOP, 4], "base:stone");
    fill(&mut b, [-13, FLOOR + 1, -29], [13, TOP, -2], "base:water");
    stand(&mut b, [0.5, f64::from(TOP + 1), -0.2]);
    use_kit(&mut b, "boat", [0.5, (TOP + 1) as f32, -2.1]);
    b.beats(100).unwrap();
    let top = b.at(0, TOP, 0).y as f64;
    let (start, now) = drive(&mut b, 60);
    assert!(start[1] > top - 2.0, "没浮住：{start:?}");
    assert!(now[2] < start[2] - 2.0, "没往前开：{now:?}");
    assert!(now[1] > top - 2.0, "开着开着沉了：{now:?}");
}

#[test]
fn every_plan_has_an_item_and_deploys() {
    let (_tmp, mut b) = roomy();
    creative(&mut b);
    say(&mut b, "/fly on".into());
    b.game.allow_flight(true);
    assert!(b.game.set_flying(true));
    for (i, id) in mw_vehicle_plan::PLANS.into_iter().enumerate() {
        assert!(b.items.id(&mw_vehicle_plan::item_of(id)).is_some(), "{id}");
        stand(&mut b, [0.5, 14.0 + 12.0 * i as f64, 0.5]);
        say(&mut b, format!("/vehicle {id}"));
    }
    b.until("看得见载具", |b| !b.game.vehicles().is_empty())
        .unwrap();
}
