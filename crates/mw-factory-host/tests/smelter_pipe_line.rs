//! 冶炼结构的物料口（暂定）：矿从箱子经物品管进入入口口，批完成时热锭放进出料口，再经物品管进冷却器出锭。
//! 手算依据（分片 README 与 balance.rs）：每批耗 3 块矿、出 2 块热锭，工时 4000 毫秒，
//! 升温每秒 100 度到 1000 度需 10 秒；冷却器每块热锭 5000 毫秒、冷却液 30 毫升。

mod smelter_site_kit;
use mw_runtime::SimPool;
use smelter_site_kit::*;

const IN: [i32; 3] = [0, 0, -1];
const OUT: [i32; 3] = [4, 0, 0];
const COOLER: [i32; 3] = [7, 0, 0];

/// 总共 `secs` 秒游戏时间，每步 `step_ms` 毫秒；返回终态摘要。
fn run_line(mut s: Site, step_ms: u64, secs: u64, split: bool) -> [u32; 9] {
    s.smelter(true);
    if split {
        // 先登记物料口，再隔开一整页设备，让冷却器落在下一页。
        s.flush();
        let crusher = mw_world::BlockRegistry::lookup(&s.reg, "base:crusher").unwrap();
        for x in -8..8 {
            for z in -8..8 {
                s.world.set_block(O.offset([x, 3, z]), crusher);
            }
        }
        s.flush();
        assert!(s.state.industry.shop.factory.machines.positions().len() > 256);
    }
    s.line();
    // 6 块铁矿加 3 块铜矿：三批。
    s.stock(&[("iron_ore", 6), ("copper_ore", 3)]);
    s.flush();
    assert_eq!(s.state.structures.snapshot().formed, 1);
    s.fire(3);
    s.run(step_ms, secs);
    let furnace = s.furnace();
    let chest = s.chest_total();
    let ml = s.tank([9, 0, 0]).read().unwrap().amount();
    [
        chest,
        s.count(IN, false, "iron_ore") + s.count(IN, false, "copper_ore"),
        furnace.delivered as u32,
        s.count(OUT, true, "hot_iron_ingot") + s.count(OUT, true, "hot_copper_ingot"),
        s.count(COOLER, true, "iron_ingot"),
        s.count(COOLER, true, "copper_ingot"),
        furnace.loaded as u32 + furnace.queued as u32,
        ml,
        s.in_transit(),
    ]
}

#[test]
fn ore_goes_in_by_pipe_hot_ingots_go_out_by_pipe_and_the_cooler_makes_ingots() {
    // 时间线：约 10 秒升温（矿经管到口的时间在升温内），三批各 4 秒接续：第 14、18、22 秒完工；
    // 热锭 4 块铁、2 块铜；冷却器逐块 5 秒、共 6 块 30 秒，最后一块约第 22 + 管程 + 30 秒前后完成。给 90 秒。
    let r = run_line(Site::open(), 250, 90, false);
    // 矿箱空、入口口空、炉内无在制、出料口无积压、管内无货。
    assert_eq!((r[0], r[1], r[3], r[6], r[8]), (0, 0, 0, 0, 0));
    // 三批交付；铁锭 2 批 x 2 = 4，铜锭 1 批 x 2 = 2；数量守恒：9 块矿 = 3 批 x 3。
    assert_eq!((r[2], r[4], r[5]), (3, 4, 2));
    // 冷却液 6 块 x 30 毫升 = 180 毫升，罐里剩 1000 - 180 - 冷却器内余量（冷却液只在开始一块时扣，罐已被抽走后留在冷却器入罐）。
    assert!(r[7] < 1000);
}

#[test]
fn smelter_and_cooler_on_different_pages_keep_the_same_accounts() {
    let run_pages = |threads: usize| {
        let mut s = Site::open();
        let pool = SimPool::new(threads).unwrap();
        assert_eq!(pool.threads(), threads);
        s.pool = Some(pool);
        run_line(s, 250, 90, true)
    };
    let serial = run_pages(1);
    assert_eq!((serial[2], serial[4], serial[5]), (3, 4, 2));
    assert_eq!(run_pages(4), serial);
}

#[test]
fn different_step_lengths_give_the_same_industrial_state() {
    // 同样 90 秒游戏时间，每步 100 毫秒与每步 500 毫秒，终态逐项相同。
    assert_eq!(
        run_line(Site::open(), 100, 90, false),
        run_line(Site::open(), 500, 90, false)
    );
}

#[test]
fn an_ore_without_a_hot_ingot_mapping_stays_in_the_port_and_no_batch_starts() {
    let mut s = Site::open();
    s.smelter(true);
    s.line();
    s.stock(&[("coal", 3)]);
    s.flush();
    s.fire(1);
    s.run(250, 20);
    let f = s.furnace();
    assert_eq!((f.delivered, f.running, f.loaded, f.queued), (0, 0, 0, 1));
    assert_eq!(f.blocked.as_deref(), Some("WaitingItems"));
    // 入口口只放行映射矿：煤被口拒收，口里一块没有。被拒的煤留在管的末段（管的规则：下游不收就留在末段），
    // 箱子加管内在途合计仍是 3 块，一块没丢；管被它堵住的问题见分片 README“待设计”。
    assert_eq!(s.count(IN, false, "coal"), 0);
    assert_eq!(s.chest_total() + s.in_transit(), 3);
}

#[test]
fn a_full_output_port_holds_back_new_batches_instead_of_losing_ingots() {
    let mut s = Site::open();
    s.smelter(true);
    s.line();
    // 出料口不接管：热铁锭容量 64，满 64 块后再放行会超出，所以停在 64。
    let hot = s.id("hot_iron_ingot");
    s.machine(OUT, |m| m.output.insert(hot, 62));
    s.clear([5, 0, 0]);
    s.stock(&[("iron_ore", 9)]);
    s.flush();
    s.fire(3);
    s.run(250, 50);
    // 62 + 2 = 64：只放行一批；其余 6 块矿仍在入口口，批数 2 仍待交。
    let f = s.furnace();
    assert_eq!((f.delivered, f.loaded, f.queued), (1, 0, 2));
    assert_eq!(s.count(OUT, true, "hot_iron_ingot"), 64);
    assert_eq!(s.count(IN, false, "iron_ore"), 6);
}

#[test]
fn batches_survive_a_save_and_finish_into_the_output_port() {
    let mut s = Site::open();
    s.smelter(true);
    s.line();
    s.stock(&[("iron_ore", 3)]);
    s.flush();
    s.fire(1);
    // 12 秒：10 秒升温加管程内，批已开工、在制。
    s.run(250, 12);
    let f = s.furnace();
    // 在制 1 批、运行 1 个工位：1 + 10。
    assert_eq!(f.loaded as u32 + f.running as u32 * 10, 11);
    let mut s = s.reopen("smelter-io");
    let f = s.furnace();
    assert_eq!((f.loaded, f.running, f.delivered), (1, 1, 0));
    s.fuel([0, 0, 3]);
    s.run(250, 20);
    assert_eq!(s.furnace().delivered, 1);
    // 管把热锭送进冷却器（5 秒冷却一块、冷却液已在罐里）：出料口、管、冷却器输入与输出合计 2 块。
    let hot = s.count(OUT, true, "hot_iron_ingot")
        + s.count(COOLER, false, "hot_iron_ingot")
        + s.in_transit();
    let cooled = s.count(COOLER, true, "iron_ingot");
    assert_eq!(hot + cooled, 2);
}
