//! 轨道站装配链。舱段和试样由发射场交接，只有地面装配在这里登记。
//! 四型舱段装配要一只联试合格舱（`orbital_works_items.rs`），也可以在联试台上做专用舱；
//! 轻量版保留一步装配。完整版装运载火箭还要整流罩、电子舱、涡轮泵和发射窗口号
//! （`launch_stack_items.rs`），补给火箭要窗口号。

use crate::whole_machines::{Entry, Topic};

// 复用发射场的四种设备，登记空表供资源工具读取。
const MACHINES: [Entry; 0] = [];

macro_rules! make {
    ($key:literal, $count:literal, $($part:expr),+ $(,)?) => {
        ($key, ($key, $count), &[$($part),+])
    };
}

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[
        ("orb_ring", "捕获环", 0x71_aa_c6),
        ("orb_hub", "对接核心舱", 0xe1_b2_50),
        ("orb_hub_ship", "核心舱运载火箭", 0x83_c1_a4),
        ("orb_datum", "对接基准", 0xa8_99_cf),
        ("orb_bus", "柔性汇流带", 0x71_aa_c6),
        ("orb_grid", "配电舱", 0xe1_b2_50),
        ("orb_grid_ship", "配电舱运载火箭", 0x83_c1_a4),
        ("orb_voltage", "电压基准", 0xa8_99_cf),
        ("orb_stack", "制氧电解堆", 0x71_aa_c6),
        ("orb_air", "供氧舱", 0xe1_b2_50),
        ("orb_air_ship", "供氧舱运载火箭", 0x83_c1_a4),
        ("orb_pressure", "压力基准", 0xa8_99_cf),
        ("orb_isolator", "隔振座", 0x71_aa_c6),
        ("orb_lab", "微重力实验舱", 0xe1_b2_50),
        ("orb_lab_ship", "实验舱运载火箭", 0x83_c1_a4),
        ("orb_blank", "实验舱空白样片", 0xa8_99_cf),
        ("orb_rack", "快换电池架", 0x71_aa_c6),
        ("orb_battery", "在轨电池组", 0xe1_b2_50),
        ("orb_power_ship", "电池补给火箭", 0x83_c1_a4),
        ("orb_flask", "隔热水箱", 0xa8_99_cf),
        ("orb_ice", "制氧冰包", 0x71_aa_c6),
        ("orb_ice_ship", "冰包补给火箭", 0xe1_b2_50),
        ("orb_seed", "定向晶种", 0x83_c1_a4),
        ("orb_crucible", "悬浮生长盒", 0xa8_99_cf),
        ("orb_crystal_ship", "长晶火箭", 0x71_aa_c6),
        ("orb_crystal", "无重力晶片", 0xe1_b2_50),
        ("orb_preform", "失重光纤预制棒", 0x83_c1_a4),
        ("orb_spool", "恒张力卷筒", 0xa8_99_cf),
        ("orb_fiber_ship", "拉丝火箭", 0x71_aa_c6),
        ("orb_fiber", "低损光纤", 0xe1_b2_50),
        ("orb_charge", "弥散粉料", 0x83_c1_a4),
        ("orb_ampoule", "无壁熔滴包", 0xa8_99_cf),
        ("orb_alloy_ship", "熔滴火箭", 0x71_aa_c6),
        ("orb_alloy", "均质合金", 0xe1_b2_50),
        ("orb_gauge", "四点标定片", 0x83_c1_a4),
        ("orb_reference", "跃迁相位基准器", 0xa8_99_cf),
    ],
    uses: &[
        make!("orb_ring", 1, ("plate_titanium", 8), ("rod_titanium", 4)),
        make!(
            "orb_hub",
            1,
            ("proven_bay", 1),
            ("actuator_t6", 2),
            ("control_board_t6", 1)
        ),
        make!(
            "orb_hub_ship",
            1,
            ("rocket_carrier", 1),
            ("orb_hub", 1),
            ("payload_fairing", 1),
            ("avionics_bay", 1),
            ("upper_turbopump", 1),
            ("launch_slot", 1)
        ),
        make!("orb_bus", 1, ("wire_gold", 8), ("plate_rubber", 4)),
        make!(
            "orb_grid",
            1,
            ("proven_bay", 1),
            ("orb_bus", 2),
            ("battery_pack_t2", 2),
            ("drive_t6", 1)
        ),
        make!(
            "orb_grid_ship",
            1,
            ("rocket_carrier", 1),
            ("orb_grid", 1),
            ("payload_fairing", 1),
            ("avionics_bay", 1),
            ("upper_turbopump", 1),
            ("launch_slot", 1)
        ),
        make!("orb_stack", 1, ("tube_titanium", 6), ("wire_tungsten", 4)),
        make!(
            "orb_air",
            1,
            ("proven_bay", 1),
            ("orb_stack", 2),
            ("ic_g3", 1)
        ),
        make!(
            "orb_air_ship",
            1,
            ("rocket_carrier", 1),
            ("orb_air", 1),
            ("payload_fairing", 1),
            ("avionics_bay", 1),
            ("upper_turbopump", 1),
            ("launch_slot", 1)
        ),
        make!("orb_isolator", 1, ("gear_tungsten", 4), ("plate_rubber", 8)),
        make!(
            "orb_lab",
            1,
            ("proven_bay", 1),
            ("orb_isolator", 3),
            ("casing_t6", 1),
            ("control_board_t6", 1)
        ),
        make!(
            "orb_lab_ship",
            1,
            ("rocket_carrier", 1),
            ("orb_lab", 1),
            ("payload_fairing", 1),
            ("avionics_bay", 1),
            ("upper_turbopump", 1),
            ("launch_slot", 1)
        ),
        make!("orb_rack", 1, ("plate_aluminum", 6), ("wire_gold", 2)),
        make!("orb_battery", 1, ("orb_rack", 1), ("battery_pack_t2", 3)),
        make!(
            "orb_power_ship",
            1,
            ("rocket_sounding", 1),
            ("orb_battery", 1),
            ("launch_slot", 1)
        ),
        make!("orb_flask", 1, ("glass", 6), ("plate_rubber", 2)),
        make!("orb_ice", 1, ("orb_flask", 1), ("ice", 4)),
        make!(
            "orb_ice_ship",
            1,
            ("rocket_sounding", 1),
            ("orb_ice", 1),
            ("launch_slot", 1)
        ),
        make!("orb_seed", 1, ("boule_silicon", 1), ("powder_silicon", 4)),
        make!("orb_crucible", 1, ("orb_seed", 1), ("plate_tungsten", 4)),
        make!(
            "orb_crystal_ship",
            1,
            ("rocket_sounding", 1),
            ("orb_crucible", 1),
            ("launch_slot", 1)
        ),
        make!("orb_preform", 1, ("glass", 8), ("powder_silicon", 2)),
        make!("orb_spool", 1, ("orb_preform", 1), ("gear_titanium", 2)),
        make!(
            "orb_fiber_ship",
            1,
            ("rocket_sounding", 1),
            ("orb_spool", 1),
            ("launch_slot", 1)
        ),
        make!(
            "orb_charge",
            1,
            ("powder_tungsten", 4),
            ("ingot_titanium", 2)
        ),
        make!("orb_ampoule", 1, ("orb_charge", 1), ("tube_titanium", 2)),
        make!(
            "orb_alloy_ship",
            1,
            ("rocket_sounding", 1),
            ("orb_ampoule", 1),
            ("launch_slot", 1)
        ),
        make!(
            "orb_gauge",
            8,
            ("orb_datum", 1),
            ("orb_voltage", 1),
            ("orb_pressure", 1),
            ("orb_blank", 1)
        ),
        make!(
            "orb_reference",
            1,
            ("orb_gauge", 1),
            ("orb_crystal", 2),
            ("orb_fiber", 4),
            ("orb_alloy", 1)
        ),
    ],
};
