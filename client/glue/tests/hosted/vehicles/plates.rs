//! 钢板船：右键铺板（方向跟着点的面走），下水，挨炮进水，拿补焊枪右键补上。
use super::carry::{fill, plain, view};
use crate::World;
use mw_net_glue::Stepper;
use mw_play::RemoteCmd;
use mw_world::BlockRegistry;

const PLATE: &str = "base:iron_hull_riveted";
/// 核心嵌在船底正中，出发后人站在舱里。
const CORE: [i32; 3] = [0, 1, -5];

fn name(b: &Stepper, rel: [i32; 3]) -> String {
    let block = b.game.block(b.at(rel[0], rel[1], rel[2])).unwrap();
    b.game.registry().def(block).unwrap().name.clone()
}

fn height(b: &Stepper) -> f64 {
    let key = b.game.vehicles()[0];
    b.game.vehicle_pose(key).unwrap().at[1]
}

/// 水池上一条敞口的铆接铁船：底和四面三层高的舷。
fn hull(b: &mut Stepper) {
    // 池子北边留足地方，南边贴着船舷：船漂不到岸上的人身上。
    fill(b, [-3, -3, -9], [3, 0, -3], "base:water");
    fill(b, [-2, 1, -7], [2, 1, -3], PLATE);
    for y in 2..=4 {
        fill(b, [-2, y, -7], [2, y, -7], PLATE);
        fill(b, [-2, y, -3], [2, y, -3], PLATE);
        fill(b, [-2, y, -6], [-2, y, -4], PLATE);
        fill(b, [2, y, -6], [2, y, -4], PLATE);
    }
    let at = b.at(CORE[0], CORE[1], CORE[2]);
    let line = format!(
        "/setblock {} {} {} base:vehicle_core:south",
        at.x, at.y, at.z
    );
    b.net.server_command(line);
    b.beats(10).unwrap();
}

/// 对着载具自己的一点（相对船底中心）看过去。
fn look_at(b: &mut Stepper, local: [f64; 3]) {
    let key = b.game.vehicles()[0];
    let pose = b.game.vehicle_pose(key).unwrap();
    let o = b.at(0, 0, 0);
    let w = pose.point_out(local);
    b.aim([w[0] - o.x as f64, w[1] - o.y as f64, w[2] - o.z as f64].map(|v| v as f32));
}

#[test]
fn a_placed_plate_runs_the_way_it_was_extended() {
    let World { bench: mut b, .. } = plain();
    b.hold("iron_hull_riveted", 4).unwrap();
    // 先放在左边一格，这样从出生点看得见它右侧的面。
    b.aim([-0.5, 1.0, -2.5]);
    b.click().unwrap();
    b.until("竖着铺下", |b| name(b, [-1, 1, -3]) == PLATE)
        .unwrap();
    b.aim([0.0, 1.5, -2.5]);
    b.click().unwrap();
    b.until("横着接出去", |b| {
        name(b, [0, 1, -3]).starts_with(PLATE)
    })
    .unwrap();
    assert_eq!(
        name(&b, [0, 1, -3]),
        format!("{PLATE}:x"),
        "从侧面接出去的板顺着东西向"
    );
}

/// 等客户端载具镜像姿态稳定（不推进世界、不发输入），避免读到旧的轮询帧。
fn settle_pose(b: &mut Stepper) {
    let key = b.game.vehicles()[0];
    let mut prev = b.game.vehicle_pose(key).unwrap().at;
    let mut steady = std::time::Instant::now();
    let deadline = steady + std::time::Duration::from_secs(3);
    while steady.elapsed() < std::time::Duration::from_millis(320)
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(40));
        b.net.receive(&mut b.game, &b.items, &mut b.inv);
        let now = b.game.vehicle_pose(key).unwrap().at;
        let moved = (0..3).any(|i| (now[i] - prev[i]).abs() > 1e-4);
        if moved {
            prev = now;
            steady = std::time::Instant::now();
        }
    }
}

#[test]
fn a_hull_floats_takes_a_hit_leaks_and_is_welded() {
    let World {
        bench: mut b,
        _tmp,
        dir,
    } = plain();
    hull(&mut b);
    // 右键出发要对着核心；发的是同一条命令。
    let core = b.at(CORE[0], CORE[1], CORE[2]);
    let launch = RemoteCmd::Vehicle {
        op: 0,
        id: 0,
        pos: [core.x, core.y, core.z],
    };
    let key = b.net.command(launch).unwrap();
    b.settle().unwrap();
    b.net
        .outcomes
        .remove(&key)
        .expect("有回话")
        .expect("能出发");
    b.until("船出现了", |b| b.game.vehicles().len() == 1)
        .unwrap();
    b.net.enable_virtual_clock();
    let ship = b.game.vehicles()[0];
    // 出发那一刻船还没动：记下前舷下层一块板在船上的位置。
    let pose = b.game.vehicle_pose(ship).unwrap();
    let o = b.at(0, 0, 0);
    let front = [o.x as f64 + 0.5, o.y as f64 + 2.5, o.z as f64 - 2.5];
    let plate = pose.point_in(front);
    b.beats(200).unwrap();
    settle_pose(&mut b);
    let afloat = height(&b);
    println!("浮着：{afloat:.3}，损伤 {:?}", b.game.hull_damage(ship));
    for _ in 0..3 {
        look_at(&mut b, plate);
        // 推进 2 拍（100ms > TURN 60ms）并同步冲刷位姿，确保服务端按最新视线开炮。
        b.beats(2).unwrap();
        let n = b.net.replies.len();
        b.net.server_command("/shell 10".to_owned());
        b.until("/shell 10", |b| b.net.replies.len() > n).unwrap();
        let (ok, msg) = &b.net.replies[n];
        assert!(*ok, "/shell 10: {msg}");
        b.beats(18).unwrap();
    }
    let hit = b.game.hull_damage(ship);
    assert!(hit.0 > 0 && hit.1 > 0, "炮弹要留下凹痕、打裂接缝：{hit:?}");
    b.beats(200).unwrap();
    settle_pose(&mut b);
    let flooded = height(&b);
    assert!(
        flooded < afloat - 0.5,
        "进水要下沉：{afloat} → {flooded}（损伤 {hit:?}）"
    );

    // 换上补焊枪，对着挨打的那块板右键。
    b.hold("welding_torch", 1).unwrap();
    look_at(&mut b, plate);
    b.click().unwrap();
    b.beats(10).unwrap();
    let welded = b.game.hull_damage(ship);
    println!("浮着 {afloat:.3}，挨炮 {hit:?} 沉到 {flooded:.3}，焊后 {welded:?}");
    assert!(welded.1 < hit.1, "焊过的缝要合上：{hit:?} → {welded:?}");

    // 整形锤敲平。
    b.hold("hull_hammer", 1).unwrap();
    look_at(&mut b, plate);
    b.click().unwrap();
    b.beats(10).unwrap();

    // 存档重开，损伤还在。
    let kept = b.game.hull_damage(ship);
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("船还在", |b| b.game.vehicles().len() == 1).unwrap();
    b.beats(10).unwrap();
    let ship = b.game.vehicles()[0];
    assert_eq!(b.game.hull_damage(ship), kept);
}
