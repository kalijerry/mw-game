//! 火箭厂端到端：板材进厂、整箭出厂，贮箱、发动机、箭体段和卫星都留在厂里；助推级能翻修再装一枚。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out, TERMINAL};
use hall_kit::Hall;

/// 留在厂里、不该从出料口出来的料。
const KEPT: [&str; 7] = [
    "rocket_tank",
    "rocket_tank_printed",
    "rocket_engine_raw",
    "rocket_engine",
    "rocket_stage",
    "rocket_booster",
    "collector_satellite",
];

/// 搭好、净化到能开工、投料、跑完，核对设备数和成品数。
fn run(devices: &[&str], goods: &[(&str, u32)], fluids: &[(&str, u32)], made: (&str, u32)) {
    let mut hall = Hall::open(None);
    let names: Vec<_> = fluids.iter().map(|f| f.0).collect();
    let out = out(build(&mut hall, "plant_terminal_rocket", &names, devices));
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let count = devices.iter().flat_map(|row| row.split('+'));
    let count = count.filter(|d| d.starts_with("rk_")).count();
    assert_eq!(view.devices as usize, count, "{view:?}");
    load(&mut hall, goods, fluids);
    hall.run(300_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(out, made.0), made.1, "{view:?}");
    for kept in KEPT {
        assert_eq!(hall.output(out, kept), 0, "{kept}");
    }
}

/// 两枚探空火箭：贮箱两只用铝板 32、钛板 8，发动机两台用钛板 16、铜板 16、芯片 2，各试一次车
/// （燃油 1000、氧 2000），总装再用芯片 2。
#[test]
fn plates_become_sounding_rockets() {
    let devices = [
        "rk_tank_welder_t6+rk_engine_bench_t6+plant_control+plant_power+plant_loader",
        "rk_test_stand_t6+plant_control+plant_power",
        "rk_sounding_bench_t6+plant_control+plant_power+plant_loader",
    ];
    let goods = [
        ("plate_aluminum", 32),
        ("plate_titanium", 24),
        ("copper_plate", 16),
        ("ic_g3", 4),
    ];
    let fluids = [("fuel_oil", 1_000), ("oxygen", 2_000)];
    run(&devices, &goods, &fluids, ("rocket_sounding", 2));
}

/// 一枚运载火箭：两段箭体用贮箱 4（一只现成，另三只铝板 48、钛板 12）、发动机 2（钛板 16、铜板 16、芯片 2）、钢板 8；
/// 卫星用电池片 16、电池包 1、芯片 4、铝板 8；整流罩再用铝板 8。
#[test]
fn a_carrier_rocket_stands_up_in_the_tower() {
    let devices = [
        "rk_tank_welder_t6+rk_engine_bench_t6+plant_control+plant_power+plant_loader",
        "rk_test_stand_t6+plant_control+plant_power",
        "rk_stage_line_t6+plant_control+plant_power+plant_loader",
        "rk_sat_bench_t6+rk_stack_tower_t6+plant_control+plant_power+plant_loader",
    ];
    let goods = [
        ("rocket_tank", 1),
        ("plate_aluminum", 64),
        ("plate_titanium", 28),
        ("copper_plate", 16),
        ("ic_g3", 6),
        ("plate_steel", 8),
        ("pv_cell_fine", 16),
        ("battery_pack_t2", 1),
    ];
    let fluids = [("fuel_oil", 1_000), ("oxygen", 2_000)];
    run(&devices, &goods, &fluids, ("rocket_carrier", 1));
}

/// 飞回来的助推级洗一遍、换碳粉隔热层，配一段新箭体和一颗卫星又是一枚。废溶剂没接出液口，直接排掉。
#[test]
fn a_flown_booster_flies_again() {
    let devices = [
        "rk_refurb_t7+plant_control+plant_power+plant_loader",
        "rk_stack_tower_t7+plant_control+plant_power+plant_loader",
    ];
    let goods = [
        ("rocket_booster_used", 1),
        ("powder_carbon", 4),
        ("rocket_stage", 1),
        ("collector_satellite", 1),
    ];
    run(
        &devices,
        &goods,
        &[("solvent", 500)],
        ("rocket_reusable", 1),
    );
}

/// 氢 500、氧 1000 灌四罐。
#[test]
fn hydrogen_and_oxygen_fill_cans() {
    let devices = ["rk_propellant_rack_t6+plant_control+plant_power"];
    let fluids = [("hydrogen", 1_000), ("oxygen", 2_000)];
    run(&devices, &[], &fluids, ("propellant_can", 8));
}
