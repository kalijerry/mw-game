//! 冶炼结构的炉渣副产、流体入口口的冷却液与入口口过滤（均暂定，待设计）。
//! 手算依据（分片 README 与 balance.rs）：每批耗 3 块矿、出 2 块热锭加 1 块炉渣，工时 4000 毫秒，
//! 每批耗冷却液 10 毫升；升温每秒 100 度到 1000 度需 10 秒，一档炉 1 个工位，批接续：
//! 第 14、18、22 秒完工。出料口每种物品容量 64。
//! 整条线的账目、步长无关与存档见 `smelter_line.rs`。

mod smelter_site_kit;
use smelter_site_kit::*;

const IN: [i32; 3] = [0, 0, -1];
const OUT: [i32; 3] = [4, 0, 0];

/// 摆好结构与产线；`feed` 给出冷却液毫升数时接流体入口口；拆掉出料口的管，货留在出料口。
fn setup(feed: Option<u32>) -> Site {
    let mut s = Site::open();
    s.smelter(true);
    s.line();
    if let Some(ml) = feed {
        s.coolant_feed(ml);
    }
    s.clear([5, 0, 0]);
    s.flush();
    s
}

#[test]
fn each_batch_leaves_two_hot_ingots_and_one_slag_in_the_output_port() {
    // 没有流体入口口（顶上仍是外壳）：不要求冷却液。6 块铁矿 + 3 块铜矿 = 三批：铁 2 批、铜 1 批。
    let mut s = setup(None);
    s.stock(&[("iron_ore", 6), ("copper_ore", 3)]);
    s.flush();
    s.fire(3);
    s.run(250, 60);
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded, f.queued), (3, 0, 0));
    // 热锭 2 x 2 = 4 块铁、1 x 2 = 2 块铜，炉渣 3 x 1 = 3 块。
    assert_eq!(s.count(OUT, true, "hot_iron_ingot"), 4);
    assert_eq!(s.count(OUT, true, "hot_copper_ingot"), 2);
    assert_eq!(s.count(OUT, true, "slag"), 3);
    // 件数守恒：9 块矿 = 6 块热锭 + 3 块炉渣；矿箱、入口口里都已清空。
    assert_eq!(s.count(IN, false, "iron_ore"), 0);
    assert_eq!(s.count(IN, false, "copper_ore"), 0);
    assert_eq!(s.chest_total(), 0);
}

#[test]
fn a_full_slag_slot_holds_back_new_batches_like_a_full_hot_ingot_slot() {
    let mut s = setup(None);
    let slag = s.id("slag");
    // 出料口先放 63 块炉渣：只剩 1 格，只够一批的 1 块；第二批要 2 块才不会超容量 64。
    s.machine(OUT, |m| m.output.insert(slag, 63));
    s.stock(&[("iron_ore", 9)]);
    s.flush();
    s.fire(3);
    s.run(250, 90);
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded, f.queued), (1, 0, 2));
    assert_eq!(s.count(OUT, true, "slag"), 64);
    assert_eq!(s.count(OUT, true, "hot_iron_ingot"), 2);
    // 另 6 块矿原样留在入口口，没有丢。
    assert_eq!(s.count(IN, false, "iron_ore"), 6);
}

#[test]
fn without_coolant_the_furnace_releases_no_new_batch_and_shows_waiting_fluid() {
    // 罐里只有 25 毫升：每批 10 毫升，放行两批后剩 5 毫升，第三批放不出。
    let mut s = setup(Some(25));
    s.stock(&[("iron_ore", 6), ("copper_ore", 3)]);
    s.flush();
    s.fire(3);
    s.run(250, 60);
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded, f.queued), (2, 0, 1));
    assert_eq!(f.blocked.as_deref(), Some("WaitingFluid"));
    assert_eq!(s.port_coolant(), 5);
    // 铁矿两批用完，铜矿 3 块没动；已出 4 块热铁锭与 2 块炉渣。
    assert_eq!(s.count(IN, false, "copper_ore"), 3);
    assert_eq!(s.count(OUT, true, "hot_iron_ingot"), 4);
    assert_eq!(s.count(OUT, true, "slag"), 2);
    // 再灌 10 毫升：5 + 10 = 15，放行第三批后剩 5 毫升，铜矿变成 2 块热铜锭与 1 块炉渣。
    s.pour([0, 3, 0], 10);
    s.run(250, 40);
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded, f.queued), (3, 0, 0));
    assert_eq!(s.port_coolant(), 5);
    assert_eq!(s.count(OUT, true, "hot_copper_ingot"), 2);
    assert_eq!(s.count(OUT, true, "slag"), 3);
}
