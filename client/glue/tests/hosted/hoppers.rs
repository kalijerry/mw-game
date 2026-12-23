//! 漏斗：箱子、漏斗、熔炉连成自动烧炼线；信号线接着拉杆时漏斗跟着停走。
//! 时钟脉冲按周期边界取样、与调用步长无关，见 `crates/mw-circuit/tests/site_hold.rs`。
use super::kit::{fill, held, run_ms};
use super::{world, World};
use mw_world::BlockPos;

/// 原料箱经漏斗向下进炉，燃料漏斗从西侧送料，炉下漏斗把成品送进成品箱。
#[test]
fn hoppers_run_a_furnace_line() {
    let mut w = world(7);
    let b = &mut w.bench;
    // 先放箱子装料，再搭漏斗：视线被挡住的箱子服务端不让碰。
    b.set([2, 5, 0], "base:chest").unwrap();
    b.set([1, 4, 0], "base:chest").unwrap();
    let (output, fuel, input) = (b.at(2, 1, 0), b.at(1, 4, 0), b.at(2, 5, 0));
    fill(b, input, "sand", 6);
    fill(b, fuel, "coal", 1);
    b.set([2, 1, 0], "base:chest").unwrap();
    b.set([2, 3, 0], "base:furnace").unwrap();
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    b.set([1, 3, 0], "base:hopper_east").unwrap();
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 40_000);
    assert_eq!(held(b, input, "sand"), 0);
    assert_eq!(held(b, output, "glass"), 6);
}

/// 上箱经漏斗落进下箱，漏斗旁贴一根信号线，另一头是 `source`。返回（世界，漏斗，下箱）。
fn drip(source: &[([i32; 3], &str)]) -> (World, BlockPos, BlockPos) {
    let mut w = world(7);
    let b = &mut w.bench;
    let hopper = [-3, 2, 0];
    b.set([-3, 1, 0], "base:chest").unwrap();
    b.set(hopper, "base:hopper_floor").unwrap();
    b.set([-3, 3, 0], "base:chest").unwrap();
    for &([x, y, z], name) in source {
        b.set([hopper[0] + x, hopper[1] + y, hopper[2] + z], name)
            .unwrap();
    }
    let top = b.at(-3, 3, 0);
    let (hopper, low) = (b.at(-3, 2, 0), b.at(-3, 1, 0));
    fill(b, top, "sand", 64);
    (w, hopper, low)
}

#[test]
fn a_lever_holds_the_hopper_and_lets_it_go() {
    let wired = [
        ([1, 0, 0], "base:signal_wire"),
        ([2, -1, 0], "base:stone"),
        ([2, 0, 0], "base:lever_on"),
    ];
    let (mut w, _, low) = drip(&wired);
    let b = &mut w.bench;
    run_ms(b, 1_000);
    let stuck = held(b, low, "sand");
    run_ms(b, 4_000);
    assert_eq!(held(b, low, "sand"), stuck, "拉杆接通时不漏");
    b.set([-1, 2, 0], "base:lever").unwrap();
    let before = held(b, low, "sand");
    run_ms(b, 4_000);
    let moved = held(b, low, "sand") - before;
    assert!((9..=11).contains(&moved), "每 400 毫秒一件：{moved}");
}

#[test]
fn breaking_a_hopper_drops_its_contents() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([-2, 0, 0], "base:hopper_floor").unwrap();
    let hopper = b.at(-2, 0, 0);
    fill(b, hopper, "sand", 9);
    b.aim([-1.5, 0.5, 0.5]);
    b.dig([-2, 0, 0]).unwrap();
    // 掉出来的沙要么躺在地上，要么已经被站在旁边的人捡起。
    let sand = b.items.id("sand").unwrap();
    b.beats_until("九个沙都在", 200, |b| {
        let lying = b.game.loose_items().filter(|d| d.item == sand.0);
        let total: u32 = lying.map(|d| d.count).sum();
        total + b.count("sand") == 9
    })
    .unwrap();
}
