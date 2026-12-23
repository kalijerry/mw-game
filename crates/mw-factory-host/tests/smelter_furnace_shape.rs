//! 冶炼结构：控制器、炉膛节、外壳与能量口搭成后成形，生成炉子并从能量口取电。
//! 布局与数值按分片 README 手算（暂定布局）：升温每秒 100 度，一批 4000 毫秒，
//! 工位数 3 节 1 个、每多 2 节加 1 个。

mod smelter_site_kit;
use smelter_site_kit::*;

/// 搭一座 `n` 节的冶炼结构，能量口外接电缆与发电机。
fn build(n: i32, controller: &str, port: &str) -> Site {
    let mut s = Site::open();
    s.put([0, 0, 0], controller);
    for d in [[0, 1, 0], [0, -1, 0], [0, 0, -1]] {
        s.put(d, "shell_t1");
    }
    s.put([0, 0, 1], port);
    for k in 1..=n {
        s.put([k, 0, 0], "smelter_chamber");
        for d in [[k, 1, 0], [k, -1, 0], [k, 0, 1], [k, 0, -1]] {
            s.put(d, "shell_t1");
        }
    }
    s.put([n + 1, 0, 0], "shell_t1");
    s.put([0, 0, 2], "cable");
    s.put([0, 0, 3], "generator");
    s.flush();
    s
}

fn fire(s: &mut Site, bricks: u32, batches: u32, deg: u32) {
    assert_eq!(s.fuel([0, 0, 3]), 64);
    s.command("furnace_bricks", &bricks.to_string()).unwrap();
    s.command("furnace_order", &format!("{batches} {deg}"))
        .unwrap();
}

#[test]
fn a_formed_smelter_heats_from_its_energy_port_and_delivers_a_batch() {
    let mut s = build(3, "smelter_controller_t1", "port_energy_t1");
    let shape = s.state.structures.snapshot();
    assert_eq!((shape.formed, shape.tracked), (1, 1));
    let (furnaces, _) = s.state.thermal.snapshot();
    assert_eq!(furnaces.len(), 1);
    assert_eq!(furnaces[0].blocked.as_deref(), Some("NoOrder"));
    fire(&mut s, 1, 1, 1000);
    // 每秒 100 度：2.5 秒后 250 度，没到配方温度，没有批次。
    s.step(2500);
    let f = s.furnace();
    assert_eq!((f.temp_deg, f.running), (250, 0));
    assert!(f.energy_used > 0);
    // 10 秒到 1000 度开第 1 批（耗 1 块砖），再 4 秒完成，共 14 秒。
    s.step(11_400);
    assert_eq!(s.furnace().delivered, 0);
    s.step(200);
    let f = s.furnace();
    assert_eq!((f.delivered, f.bricks), (1, 0));
}

#[test]
fn seven_chambers_run_three_batches_side_by_side() {
    let mut s = build(7, "smelter_controller_t1", "port_energy_t1");
    fire(&mut s, 1, 3, 1000);
    // 7 节三个工位：三批同时开工，同样在第 14 秒前后一起完成。
    s.step(10_200);
    assert_eq!(s.furnace().running, 3);
    s.step(4000);
    assert_eq!(s.furnace().delivered, 3);
}

#[test]
fn a_broken_smelter_stops_taking_orders_and_the_furnace_goes_with_the_controller() {
    let mut s = build(3, "smelter_controller_t2", "port_energy_t1");
    assert_eq!(s.state.structures.snapshot().formed, 1);
    // 少一格外壳就不成形，订单被拒绝。
    s.clear([2, 1, 0]);
    s.flush();
    assert_eq!(s.state.structures.snapshot().formed, 0);
    assert_eq!(s.furnace().blocked.as_deref(), Some("unformed"));
    assert!(s.command("furnace_order", "1 1000").is_err());
    // 补上又成形；拆掉控制器，炉子一起没有。
    s.put([2, 1, 0], "shell_t3");
    s.flush();
    assert_eq!(s.state.structures.snapshot().formed, 1);
    s.clear([0, 0, 0]);
    s.flush();
    assert!(s.state.thermal.snapshot().0.is_empty());
}

#[test]
fn slicing_game_time_differently_gives_the_same_furnace() {
    let state = |step: u64, steps: u32| {
        let mut s = build(5, "smelter_controller_t1", "port_energy_t1");
        fire(&mut s, 1, 2, 1000);
        for _ in 0..steps {
            s.step(step);
        }
        let f = s.furnace();
        (f.temp_deg, f.delivered, f.running, f.bricks, f.energy_used)
    };
    // 总共 15 秒游戏时间，按每步 50 毫秒与每步 250 毫秒推进，结果一致。
    assert_eq!(state(50, 300), state(250, 60));
}

#[test]
fn a_port_above_the_supply_tier_gets_no_heat_while_a_lower_port_does() {
    // 供电是一档发电机：二档能量口接不上一档电网，一档能量口可以（控制器取二者较低档）。
    let heat = |port: &str| {
        let mut s = build(3, "smelter_controller_t4", port);
        fire(&mut s, 1, 1, 1000);
        s.step(2000);
        s.furnace().temp_deg
    };
    assert_eq!(heat("port_energy_t1"), 200);
    assert_eq!(heat("port_energy_t2"), 0);
}

#[test]
fn heat_orders_and_bricks_survive_a_save_and_reload() {
    let mut s = build(3, "smelter_controller_t1", "port_energy_t1");
    fire(&mut s, 1, 1, 1000);
    s.step(5000);
    let before = s.furnace();
    assert_eq!(before.temp_deg, 500);
    let mut s = s.reopen("smelter-shape");
    assert_eq!(s.state.structures.snapshot().formed, 1);
    assert_eq!(s.furnace().temp_deg, before.temp_deg);
    assert_eq!(s.furnace().bricks, 1);
    // 再烧 9 秒：从 500 度共 14 秒，正好完成这一批。
    s.fuel([0, 0, 3]);
    s.step(9100);
    assert_eq!(s.furnace().delivered, 1);
}
