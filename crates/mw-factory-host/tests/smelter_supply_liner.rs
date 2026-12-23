//! 冶炼结构的耗材口（耐火砖）、炉衬格（炉衬限制目标炉温）与排放口（烟尘）。均暂定，待设计。
//! 手算依据（分片 README 与 balance.rs）：一档炉升温每秒 100 度，到 1000 度需 10 秒；一批工时 4000 毫秒，
//! 3 批接续；第 1、21、41…批开工时扣一块耐火砖，所以 3 批只扣 1 块；每批出 1 件烟尘；排放口每种物品容量 64；
//! 耗材口的耐火砖按“炉里备 1 块”补进炉。步长无关的砖与烟尘账目见 `smelter_ports.rs`。

mod smelter_site_kit;
use smelter_site_kit::*;

const SUPPLY: [i32; 3] = [-1, 0, 0];
const EXHAUST: [i32; 3] = [-1, 1, 0];
const IN: [i32; 3] = [0, 0, -1];

/// 摆好结构与产线，再按需摆耗材口与排放口。
fn setup(supply: bool, exhaust: bool) -> Site {
    let mut s = Site::open();
    s.smelter(true);
    s.line();
    if supply {
        s.put(SUPPLY, "port_supply");
    }
    if exhaust {
        s.put(EXHAUST, "port_exhaust");
    }
    s.flush();
    s
}

/// 下订单（不送砖）：返回命令是否被接受。
fn order(s: &mut Site, batches: u32, deg: u32) -> bool {
    s.command("furnace_order", &format!("{batches} {deg}"))
        .is_ok()
}

/// 往口机器的入料库存里放物品，返回放进去的件数。
fn put(s: &mut Site, d: [i32; 3], key: &str, n: u32) -> u32 {
    let id = s.id(key);
    s.machine(d, |m| m.input.insert(id, n))
}

fn take(s: &mut Site, d: [i32; 3], key: &str, n: u32) -> u32 {
    let id = s.id(key);
    s.machine(d, |m| m.input.extract(id, n))
}

#[test]
fn bricks_come_from_the_supply_port_and_every_brick_stays_in_one_place() {
    let mut s = setup(true, false);
    // 耗材口只收耐火砖（容量 64）和炉衬，别的物品被拒收。
    assert_eq!(put(&mut s, SUPPLY, "refractory_brick", 2), 2);
    assert_eq!(put(&mut s, SUPPLY, "iron_ore", 5), 0);
    s.stock(&[("iron_ore", 9)]);
    s.flush();
    assert!(order(&mut s, 3, 1000));
    s.run(250, 60);
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded, f.queued), (3, 0, 0));
    // 3 批只在第 1 批开工时扣 1 块砖；2 块砖 = 已扣 1 + 炉里备着 1 + 耗材口剩 0。
    let in_port = s.count(SUPPLY, false, "refractory_brick");
    assert_eq!((f.bricks, in_port), (1, 0));
}

#[test]
fn without_bricks_the_batch_waits_and_shows_missing_bricks_until_one_arrives() {
    let mut s = setup(true, false);
    s.stock(&[("iron_ore", 3)]);
    s.flush();
    assert!(order(&mut s, 1, 1000));
    s.run(250, 30);
    let f = s.furnace();
    // 矿已取走、批已交给炉子，但没有砖开不了工。
    assert_eq!((f.delivered, f.loaded), (0, 1));
    assert_eq!(f.blocked.as_deref(), Some("MissingBricks"));
    put(&mut s, SUPPLY, "refractory_brick", 1);
    s.run(250, 20);
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded), (1, 0));
    assert_eq!(f.blocked.as_deref(), Some("NoOrder"));
}

#[test]
fn each_batch_puts_one_soot_in_the_exhaust_port_and_a_full_port_holds_new_batches_back() {
    let mut s = setup(false, true);
    s.stock(&[("iron_ore", 9)]);
    s.flush();
    s.fire(3);
    s.run(250, 60);
    assert_eq!(s.count(EXHAUST, true, "soot"), 3);
    assert_eq!(s.furnace().delivered, 3);
    // 清空后只给排放口留 1 格：第一批放行（占 1），第二批要 2 格才放得下，被挡住。
    let soot = s.id("soot");
    s.machine(EXHAUST, |m| {
        m.output.extract(soot, 3);
        m.output.insert(soot, 63)
    });
    s.stock(&[("iron_ore", 9)]);
    s.flush();
    assert!(order(&mut s, 3, 1000));
    s.run(250, 90);
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded, f.queued), (4, 0, 2));
    assert_eq!(f.blocked.as_deref(), Some("ExhaustFull"));
    assert_eq!(s.count(EXHAUST, true, "soot"), 64);
    // 另 6 块矿原样留在入口口，没有丢；取走烟尘后继续。
    assert_eq!(s.count(IN, false, "iron_ore"), 6);
    s.machine(EXHAUST, |m| m.output.extract(soot, 64));
    s.run(250, 60);
    let f = s.furnace();
    assert_eq!((f.delivered, f.queued), (6, 0));
    assert_eq!(s.count(EXHAUST, true, "soot"), 2);
}

#[test]
fn a_furnace_without_an_exhaust_port_makes_no_soot() {
    let mut s = setup(false, false);
    s.stock(&[("iron_ore", 3)]);
    s.flush();
    s.fire(1);
    s.run(250, 40);
    assert_eq!(s.furnace().delivered, 1);
    assert_eq!(s.count([4, 0, 0], true, "soot"), 0);
}

#[test]
fn the_liner_slot_caps_the_target_temperature_by_the_best_liner_installed() {
    let mut s = setup(true, false);
    // 没装炉衬不设上限：5000 度的订单可以下。
    assert!(order(&mut s, 1, 5000));
    // 一档炉衬最高 2000 度、三档 4500 度（分片 industry-structures-2）：目标不得超过最高一档。
    assert_eq!(put(&mut s, SUPPLY, "liner_t1", 1), 1);
    // 炉衬格每种只一格，装上不消耗。
    assert_eq!(put(&mut s, SUPPLY, "liner_t1", 1), 0);
    assert!(!order(&mut s, 1, 2500));
    assert!(order(&mut s, 1, 2000));
    assert_eq!(put(&mut s, SUPPLY, "liner_t3", 1), 1);
    assert!(!order(&mut s, 1, 4600));
    assert!(order(&mut s, 1, 4500));
    // 低于配方温度（1000 度）的订单照旧拒绝。
    assert!(!order(&mut s, 1, 900));
}

#[test]
fn replacing_the_liner_with_a_weaker_one_clamps_the_running_target() {
    let mut s = setup(true, false);
    put(&mut s, SUPPLY, "refractory_brick", 1);
    put(&mut s, SUPPLY, "liner_t3", 1);
    s.stock(&[("iron_ore", 3)]);
    s.flush();
    assert!(order(&mut s, 1, 3000));
    // 订单下好后、放行前换成一档炉衬：炉子只升到 2000 度。
    assert_eq!(take(&mut s, SUPPLY, "liner_t3", 1), 1);
    put(&mut s, SUPPLY, "liner_t1", 1);
    let mut hottest = 0;
    for _ in 0..240 {
        s.step(250);
        hottest = hottest.max(s.furnace().temp_deg);
    }
    assert_eq!(s.furnace().delivered, 1);
    assert!(hottest <= 2000, "最高炉温 {hottest}");
}
