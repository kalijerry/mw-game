//! 摆法和条件：去应力炉几座、磁敏设备远近、屏蔽板、超导磁体、冷却水和电网。

use super::*;

/// 烧一个锌坯，返回走了几秒和有没有回压；散回粉时没有。
fn sinter(build: impl FnOnce(&mut Shop)) -> Option<(u64, bool)> {
    let mut shop = Shop::new();
    build(&mut shop);
    shop.flush();
    shop.stock(FURNACE_AT, "dense_blank_zinc", 1);
    let secs = shop.until(FURNACE_AT, "powder_sleeve_hot", 2_000);
    let done = shop.state.dense_works.take_done();
    let good = shop.take(FURNACE_AT, "dense_core_zinc") == 1;
    let back = shop.take(FURNACE_AT, "powder_zinc");
    assert_eq!(back, if good { 0 } else { 800 });
    good.then_some((secs, done.repressed == 1))
}

fn cutter(shop: &mut Shop, x: i32) {
    shop.put(FURNACE_AT.offset([x, 0, 0]), "laser_cutter");
}

#[test]
fn a_furnace_away_from_sensitive_devices_skips_the_repress() {
    let alone = sinter(|_| {}).unwrap();
    let far = sinter(|s| cutter(s, 7)).unwrap();
    let near = sinter(|s| cutter(s, 4)).unwrap();
    assert_eq!(far, alone);
    assert!(!alone.1 && near.1);
    assert!(near.0 >= alone.0 + 90, "近 {near:?}，远 {far:?}");
    // 挤三台就烧废，三块屏蔽板又救回来。
    let crowd = |s: &mut Shop| (3..6).for_each(|x| cutter(s, x));
    assert_eq!(sinter(crowd), None);
    let shielded = sinter(|s| {
        crowd(s);
        (-1..2).for_each(|z| s.put(FURNACE_AT.offset([1, 0, z]), "mu_panel"));
    });
    assert_eq!(shielded, Some(alone));
}

#[test]
fn a_second_oven_shortens_each_blank() {
    let press = |ovens: i32| {
        let mut shop = Shop::new();
        for z in 1..ovens {
            shop.put(PRESS_AT.offset([0, 0, z]), "relief_oven");
        }
        shop.flush();
        shop.charge("iron", 1_000);
        shop.until(PRESS_AT, "dense_blank_iron", 600)
    };
    let (one, two) = (press(1), press(2));
    assert_eq!(one - two, 40, "两次退火各省 20 秒");
}

#[test]
fn a_cold_magnet_lets_the_press_take_two_fast_stages() {
    let run = |magnet: bool| {
        let mut shop = Shop::new();
        if magnet {
            // 凉水塔、制冷机排成一行，低温管拐到贴着压机的磁体。
            let row = |x: i32| PRESS_AT.offset([x, 0, 4]);
            shop.creative(row(-10), "cooling_tower_wet_t4");
            shop.put(row(-9), "cooling_water_main");
            shop.put(row(-8), "cooling_water_main");
            shop.wired(row(-7), "helium_refrigerator_t6", 6);
            (-6..=0).for_each(|x| shop.put(row(x), "cryo_pipe_vacuum"));
            for z in 2..4 {
                shop.put(PRESS_AT.offset([0, 0, z]), "cryo_pipe_vacuum");
            }
            shop.put(PRESS_AT.offset([0, 0, 1]), "sc_magnet");
            shop.flush();
            shop.fill(row(-10), "water");
            shop.fill(row(-7), "helium");
        }
        shop.press(PRESS_AT, "dense_pace");
        shop.run(5_000, 1_000);
        let field = shop.read(PRESS_AT).work.unwrap().rig.field;
        shop.charge("iron", 1_000);
        shop.run(200_000, 1_000);
        (field, shop.take(PRESS_AT, "dense_blank_iron"))
    };
    assert_eq!(run(false), (false, 0));
    assert_eq!(run(true), (true, 1));
}

#[test]
fn it_waits_for_water_a_strong_grid_and_room() {
    let mut shop = Shop::new();
    shop.stock(FURNACE_AT, "dense_blank_zinc", 2);
    let pipe = TOWER_AT.offset([3, 0, 0]);
    shop.put(pipe, "plant_wall");
    shop.flush();
    shop.run(5_000, 1_000);
    assert_eq!(shop.read(FURNACE_AT).wait, Some(Wait::Cooling));
    shop.put(pipe, "cooling_water_main");
    shop.flush();
    shop.power(4, 5_000);
    shop.run(5_000, 1_000);
    assert_eq!(shop.read(FURNACE_AT).wait, Some(Wait::Power));
    shop.power(5, 5_000);
    let core = shop.item("dense_core_zinc");
    let room = shop.with(FURNACE_AT, |tray| tray.output.insert(core, 1_000_000));
    shop.run(600_000, 1_000);
    let read = shop.read(FURNACE_AT);
    assert_eq!((read.made, read.wait), (1, Some(Wait::Full)));
    shop.with(FURNACE_AT, |tray| tray.output.extract(core, room));
    shop.run(300_000, 1_000);
    assert_eq!(shop.read(FURNACE_AT).made, 2);
}

#[test]
fn a_blank_no_device_wants_in_that_orientation_stays_out() {
    let mut shop = Shop::new();
    shop.press(FURNACE_AT, "dense_aim:1");
    shop.stock(FURNACE_AT, "dense_blank_zinc", 1);
    shop.run(5_000, 1_000);
    assert_eq!(shop.read(FURNACE_AT).wait, Some(Wait::Unsuited));
    shop.press(FURNACE_AT, "dense_aim:2");
    shop.until(FURNACE_AT, "thermal_core_zinc", 600);
}
