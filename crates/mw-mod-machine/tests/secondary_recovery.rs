//! 二次资源回收：遗迹残件和拆下的旧电机走到能进萃取线的混合稀土和金属。
//! 期望件数按工序表推导（数值暂定）。

mod kit;
use kit::{pick, place};
use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::BlockPos;

fn item(shop: &Workshop, key: &str) -> u32 {
    shop.items().id(key).unwrap_or_else(|| panic!("缺 {key}")).0
}

/// 在化工控制器里跑一批，核对出料口里各物品的件数。
fn step(put: (&str, u32), fluid: (&str, u32), want: &[(&str, u32)]) {
    let (mut shop, spot): (Workshop, BlockPos) = place("base:chem_controller_t3");
    let id = shop.fluid_id(fluid.0).unwrap();
    shop.read_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(id, fluid.1).unwrap();
    })
    .unwrap();
    let id = item(&shop, put.0);
    shop.with_machine(spot, |m| ItemIo::insert(m, id, put.1))
        .unwrap();
    pick(&mut shop, spot, put.0, want[0].0);
    shop.advance(13_000).unwrap();
    for (key, n) in want {
        let id = item(&shop, key);
        let got = shop.read_machine(spot, |m| m.output.count(id)).unwrap();
        assert_eq!(got, *n, "{} 出 {key}", put.0);
    }
}

#[test]
fn old_motors_come_back_as_mixed_rare_earths() {
    step(
        ("ruin_scrap_motor", 4),
        ("water", 500),
        &[("magnet_scrap", 2)],
    );
    step(
        ("motor_rare_earth", 1),
        ("water", 500),
        &[("magnet_scrap", 1)],
    );
    step(
        ("magnet_scrap", 8),
        ("hydrochloric_acid", 1000),
        &[("light_earth_mix", 3), ("heavy_earth_mix", 1)],
    );
}

#[test]
fn old_boards_are_roasted_then_leached() {
    step(
        ("ruin_scrap_board", 4),
        ("oxygen", 500),
        &[("board_ash", 2)],
    );
    step(
        ("board_ash", 4),
        ("nitric_acid", 500),
        &[
            ("copper_ingot", 2),
            ("powder_silver", 1),
            ("powder_palladium", 1),
        ],
    );
}
