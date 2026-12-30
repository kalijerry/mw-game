//! 磁钢粉路线：速凝、氢碎后压型出坯更多，废磁钢也能走氢碎短回路。
//! 期望件数按工序表推导（数值暂定）。

mod bench;
mod kit;
use bench::powered;
use kit::{pick, place};
use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::BlockPos;

fn item(shop: &Workshop, key: &str) -> u32 {
    shop.items().id(key).unwrap_or_else(|| panic!("缺 {key}")).0
}

/// 在一台机器里跑一批，核对出料口的件数。
fn step(machine: &str, put: &[(&str, u32)], gas: Option<(&str, u32)>, want: (&str, u32)) {
    // 不分档的退火炉用台架通电。
    let (mut shop, spot): (Workshop, BlockPos) = if machine == "base:annealing_furnace" {
        powered(machine, 3)
    } else {
        place(machine)
    };
    if let Some((key, ml)) = gas {
        let id = shop.fluid_id(key).unwrap();
        shop.read_machine(spot, |m| {
            m.tanks_in[0].write().unwrap().fill(id, ml).unwrap();
        })
        .unwrap();
    }
    for (key, n) in put {
        let id = item(&shop, key);
        shop.with_machine(spot, |m| ItemIo::insert(m, id, *n))
            .unwrap();
    }
    if shop.must_pick_at(spot) {
        pick(&mut shop, spot, put[0].0, want.0);
    }
    shop.advance(9_000).unwrap();
    let id = item(&shop, want.0);
    let got = shop.read_machine(spot, |m| m.output.count(id)).unwrap();
    assert_eq!(got, want.1, "{machine} 出 {}", want.0);
}

#[test]
fn flakes_are_decrepitated_and_pressed_into_more_compacts() {
    step(
        "base:annealing_furnace",
        &[("magnet_blank", 4)],
        Some(("nitrogen", 1000)),
        ("magnet_flake", 4),
    );
    step(
        "base:chem_controller_t3",
        &[("magnet_flake", 4)],
        Some(("hydrogen", 500)),
        ("magnet_powder", 4),
    );
    step(
        "base:press_t2",
        &[("magnet_powder", 4), ("oxide_praseodymium", 1)],
        None,
        ("oriented_compact", 8),
    );
}

#[test]
fn magnet_scrap_takes_the_short_loop() {
    step(
        "base:chem_controller_t3",
        &[("magnet_scrap", 4)],
        Some(("hydrogen", 500)),
        ("magnet_powder", 3),
    );
}
