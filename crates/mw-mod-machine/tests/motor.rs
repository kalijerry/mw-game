//! 硅钢、绕组和电机链：从硅钢锭到恒速电机走一遍机器工序，再比单机电机的几种摆法。

mod bench;

use bench::{matches, powered};
use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

/// 在通电的 `device` 上按进出料认一条配方做一批，返回 `out` 的件数。
fn run(device: &str, inputs: &[(&str, u32)], out: &str) -> u64 {
    let power = if device.ends_with("t2") { 2 } else { 3 };
    let (mut shop, spot) = powered(device, power);
    let want = (shop.recipes_at(spot).into_iter())
        .find(|r| matches(&shop, r, inputs, out))
        .unwrap_or_else(|| panic!("{device} 没有出 {out} 的配方"))
        .id;
    shop.set_recipe_choice(spot, Some(want)).unwrap();
    for &(key, n) in inputs {
        if let Some(fluid) = shop.fluid_id(key) {
            shop.with_machine(spot, |m| {
                m.tanks_in[0].write().unwrap().fill(fluid, n).unwrap();
            })
            .unwrap();
        } else {
            let item = shop.items().id(key).unwrap().0;
            shop.with_machine(spot, |m| ItemIo::insert(m, item, n))
                .unwrap();
        }
    }
    shop.advance(60_000).unwrap();
    let item = shop.items().id(out).unwrap().0;
    shop.read_machine(spot, |m| u64::from(m.output.count(item)))
        .unwrap()
}

#[test]
fn silicon_steel_becomes_a_balanced_motor() {
    let cast = run(
        "base:caster_t2",
        &[("ferrosilicon", 1), ("molten_steel", 400)],
        "ingot_silicon_steel",
    );
    assert_eq!(cast, 4);
    let annealed = run(
        "base:annealing_furnace",
        &[("silicon_sheet_thick", 4), ("nitrogen", 500)],
        "silicon_sheet_motor",
    );
    assert_eq!(annealed, 4);
    let punch = [("silicon_sheet_motor", 4)];
    assert_eq!(run("base:lamination_punch", &punch, "stator_lamination"), 4);
    assert_eq!(run("base:lamination_punch", &punch, "silicon_scrap"), 1);
    let wire = [("wire", 8), ("insulating_varnish", 1)];
    assert_eq!(run("base:enamel_tower", &wire, "enameled_copper"), 8);
    let coil = [("coil_copper", 4), ("insulating_varnish", 1)];
    let wet = run("base:vacuum_impregnator", &coil, "winding_untested_copper");
    assert_eq!(wet, 4);
    // 八个里固定有一个匝间短路，拆回铜线。
    let test = [("winding_untested_copper", 8)];
    assert_eq!(run("base:motor_test_bench", &test, "winding_copper"), 7);
    assert_eq!(run("base:motor_test_bench", &test, "wire"), 4);
    let raw = [("motor_raw", 1)];
    assert_eq!(run("base:motor_test_bench", &raw, "motor_constant"), 1);
}

/// 一台设备接着电缆，按 `extra` 在旁边再摆几格，返回它被电机带快的百分比。
fn boost(device: &str, extra: &[(BlockPos, &str)]) -> u32 {
    let (mut shop, spot) = powered(device, 3);
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    let base = [
        (BlockPos::new(0, 1, 1), "base:solar_panel_t3"),
        (BlockPos::new(1, 1, 1), "base:cable_t3"),
        (spot, device),
    ];
    world.drain_events();
    for (pos, name) in base.into_iter().chain(extra.iter().copied()) {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    boosted(&mut shop, spot)
}

fn boosted(shop: &mut Workshop, spot: BlockPos) -> u32 {
    shop.read_machine(spot, |m| m.motor_boost()).unwrap()
}

/// 电机贴在机器右侧，身后接一段电缆。
fn motor(name: &str) -> [(BlockPos, &str); 4] {
    [
        (BlockPos::new(1, 1, 0), "base:cable_t3"),
        (BlockPos::new(2, 1, 0), "base:cable_t3"),
        (BlockPos::new(3, 1, 0), "base:cable_t3"),
        (BlockPos::new(3, 1, 1), name),
    ]
}

#[test]
fn a_motor_needs_a_cable_and_thin_laminations_waste_less() {
    let press = "base:press_t3";
    assert_eq!(boost(press, &[]), 0);
    assert_eq!(boost(press, &motor("base:motor_unit")), 15);
    assert_eq!(boost(press, &motor("base:motor_unit_low_loss")), 30);
    // 没接电缆的电机只占地方。
    assert_eq!(boost(press, &motor("base:motor_unit")[3..]), 0);
}

#[test]
fn hot_machines_refuse_motors_with_low_insulation() {
    let caster = "base:caster_t2";
    assert_eq!(boost(caster, &motor("base:motor_unit")), 0);
    assert_eq!(boost(caster, &motor("base:motor_unit_heat")), 15);
    let converter = "base:foundry_controller_t3";
    assert_eq!(boost(converter, &motor("base:motor_unit_heat")), 0);
    assert_eq!(boost(converter, &motor("base:motor_unit_furnace")), 15);
}
