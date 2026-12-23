//! 面板厂端到端：基板玻璃进厂，显示屏出厂，中间的镀膜玻璃、阵列和屏片都留在厂里。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out, TERMINAL};
use hall_kit::Hall;

/// 留在厂里、不该从出料口出来的料。
const KEPT: [&str; 7] = [
    "panel_filmed",
    "panel_exposed",
    "panel_array",
    "panel_cell",
    "panel_module",
    "panel_lit",
    "panel_thin",
];

/// 搭好、净化到能开工、投料、跑完，核对设备数和成品数。
fn run(devices: &[&str], goods: &[(&str, u32)], fluids: &[(&str, u32)], made: (&str, u32)) {
    let mut hall = Hall::open(None);
    let names: Vec<_> = fluids.iter().map(|f| f.0).collect();
    let out = out(build(&mut hall, "plant_terminal_display", &names, devices));
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let count = devices.iter().flat_map(|row| row.split('+'));
    let count = count.filter(|d| d.starts_with("dp_")).count();
    assert_eq!(view.devices as usize, count, "{view:?}");
    load(&mut hall, goods, fluids);
    hall.run(240_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(out, made.0), made.1, "{view:?}");
    for kept in KEPT {
        assert_eq!(hall.output(out, kept), 0, "{kept}");
    }
}

/// 4 张玻璃镀膜用 1 块铜板，曝光、刻蚀各一批；阵列两张一对，配彩膜玻璃 4，灌液晶两批（石脑油 200），
/// 切出 24 块；贴片 6 批，用芯片 6、塑料板 6，全部点亮。废药液没接出液口，直接排掉，不堵。
#[test]
fn glass_becomes_backlit_screens() {
    let devices = [
        "dp_coater_t5+dp_stepper_t5+plant_control+plant_power",
        "dp_etcher_t5+dp_cell_line_t5+plant_control+plant_power+plant_loader",
        "dp_bonder_t5+dp_tester_t5+plant_control+plant_power+plant_loader",
    ];
    let goods = [
        ("substrate_glass", 8),
        ("copper_plate", 1),
        ("ic_g2", 6),
        ("plate_plastic", 6),
    ];
    let fluids = [("distilled_water", 200), ("solvent", 200), ("naphtha", 200)];
    run(&devices, &goods, &fluids, ("display_panel", 24));
}

/// 同样 4 张阵列改蒸发光层：两批用碳粉 4、铝粉 2；封装两批用塑料板 2、氮 400，切出 24 片，贴芯片 6。
/// 比液晶屏少用 4 张玻璃，也不要背光板。
#[test]
fn the_same_glass_becomes_self_lit_screens() {
    let devices = [
        "dp_coater_t5+dp_stepper_t5+plant_control+plant_power",
        "dp_etcher_t5+dp_evaporator_t6+plant_control+plant_power",
        "dp_sealer_t6+dp_bonder_t6+plant_control+plant_power+plant_loader",
    ];
    let goods = [
        ("substrate_glass", 4),
        ("copper_plate", 1),
        ("powder_carbon", 4),
        ("powder_aluminum", 2),
        ("plate_plastic", 2),
        ("ic_g3", 6),
    ];
    let fluids = [
        ("distilled_water", 200),
        ("solvent", 200),
        ("nitrogen", 400),
    ];
    run(&devices, &goods, &fluids, ("display_panel_fine", 24));
}
