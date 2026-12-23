//! 核电站辅助厂房与外围设施的模块图：冷却塔、循环水泵房、开关站。
//!
//! 与 [`hall`](super::hall) 不同，这三座模块没有对应的设备控制器，坐标相对西北下角 `[0, 0, 0]`，
//! `y = 0` 是地面/基础层，可直接交给厂房图纸系统按任意朝向一键铺设。
//! 全部方块都是生存可获取、单朝向的常规方块，不改动反应堆与汽轮机的发电数值。

use super::hall::{HallCell, Sketch};

/// 冷却塔模块编号。
pub const COOLING_TOWER_HALL_ID: &str = "base:cooling_tower_module";
/// 循环水泵房模块编号。
pub const PUMP_HOUSE_HALL_ID: &str = "base:pump_house_module";
/// 开关站模块编号。
pub const SWITCHYARD_HALL_ID: &str = "base:switchyard_module";

/// 全部核电站辅助模块编号，顺序固定。
pub const AUX_HALLS: &[&str] = &[
    COOLING_TOWER_HALL_ID,
    PUMP_HOUSE_HALL_ID,
    SWITCHYARD_HALL_ID,
];

const CONCRETE: &str = "base:concrete";
const SLATE: &str = "base:vault_slate_brick";
const WALL: &str = "base:plant_wall";
const TRIM: &str = "base:plant_housing";
const ROOF: &str = "base:plant_roof";
const GLASS: &str = "base:plant_glass";
const COLUMN: &str = "base:plant_column";
const TRUSS: &str = "base:plant_truss";
const FAN: &str = "base:plant_exhaust";
const GRATE: &str = "base:floor_grate";
const RAIL: &str = "base:fence_steel";
const LIGHT: &str = "base:vault_panel_lit_bright";
const DOOR_STEEL: &str = "base:door_steel";
const SHUTTER: &str = "base:door_shutter";
const PLUME: &str = "base:cooling_tower";
const PIPE: &str = "base:fluid_pipe_t3";
const PORT_FLUID_IN: &str = "base:port_fluid_in_t3";
const PORT_FLUID_OUT: &str = "base:port_fluid_out_t3";
const PORT_ENERGY_T3: &str = "base:port_energy_t3";
const PORT_ENERGY_T6: &str = "base:port_energy_t6";
const LINE_T1: &str = "base:line_casing_t1";
const LINE_T3: &str = "base:line_casing_t3";
const SHELL_T3: &str = "base:shell_t3";
const COPPER: &str = "base:copper_block";
const INSULATOR: &str = "base:insulator";
const CABLE_T5: &str = "base:cable_t5";

/// 按模块编号取得逐格图，按位置排序、每格只出现一次；未知编号返回 `None`。
pub fn aux_hall_cells(id: &str) -> Option<Vec<HallCell>> {
    let mut sketch = Sketch::default();
    match id {
        COOLING_TOWER_HALL_ID => cooling_tower(&mut sketch),
        PUMP_HOUSE_HALL_ID => pump_house(&mut sketch),
        SWITCHYARD_HALL_ID => switchyard(&mut sketch),
        _ => return None,
    }
    Some(sketch.into_cells())
}

/// 辅助模块的 `(终端位置, 最后一格)`，供 `HallPrint` 与测试共用同一份尺寸。
pub fn aux_hall_bounds(id: &str) -> Option<([i32; 3], [i32; 3])> {
    match id {
        COOLING_TOWER_HALL_ID => Some(([1, 1, 1], [20, 24, 20])),
        PUMP_HOUSE_HALL_ID => Some(([2, 1, 1], [20, 8, 12])),
        SWITCHYARD_HALL_ID => Some(([1, 1, 1], [24, 11, 16])),
        _ => None,
    }
}

/// 双曲线冷却塔（21×25×21）：混凝土基座、底部斜柱进风、双曲线塔身、收腰汽口格栅与前后进出水管。
/// 收腰处 `base:cooling_tower` 连成一整片，汽轮机运转时会自动冒白汽。
fn cooling_tower(s: &mut Sketch) {
    let (cx, cz, h) = (10_i32, 10_i32, 24_i32);
    let (base, neck, waist) = (9.0_f64, 5.4_f64, 17.0_f64);
    let slope = waist / ((base / neck).powi(2) - 1.0).sqrt();

    // 西北角终端踏板与塔底水池垫层。
    s.fill([0, 0, 0], [3, 0, 3], Some(CONCRETE));
    for x in 0..=20 {
        for z in 0..=20 {
            let d = (((x - cx).pow(2) + (z - cz).pow(2)) as f64).sqrt();
            if d <= 10.0 {
                s.put([x, 0, z], if d > 8.0 { SLATE } else { CONCRETE });
            }
        }
    }

    // 双曲线外壳与底部斜柱进风口。
    for y in 1..=h {
        let r = neck * (1.0 + ((y as f64 - waist) / slope).powi(2)).sqrt();
        for x in 0..=20 {
            for z in 0..=20 {
                let (dx, dz) = (x - cx, z - cz);
                let d = ((dx * dx + dz * dz) as f64).sqrt();
                if !(r - 1.15 < d && d <= r + 0.35) {
                    continue;
                }
                if y >= 4 {
                    let ring = y == 4 || y >= h - 1;
                    s.put([x, y, z], if ring { TRIM } else { CONCRETE });
                } else {
                    let deg = (dz as f64).atan2(dx as f64).to_degrees().rem_euclid(30.0);
                    let lean = (y as f64 - 2.0) * 3.0;
                    if (deg - 15.0 - lean).abs() < 6.5 || (deg - 15.0 + lean).abs() < 6.5 {
                        s.put([x, y, z], TRIM);
                    }
                }
            }
        }
    }

    // 收腰处（y=17）镂空汽口格栅，正交连通成一个整体汽口。
    for x in 0..=20 {
        for z in 0..=20 {
            let (dx, dz) = (x - cx, z - cz);
            let d = ((dx * dx + dz * dz) as f64).sqrt();
            if d <= neck - 0.8 && (dx % 2 == 0 || dz % 2 == 0) {
                s.put([x, waist as i32, z], PLUME);
            }
        }
    }

    // 池内检修格栅走道与照明灯。
    s.fill([cx - 1, 1, 1], [cx + 1, 1, 19], Some(GRATE));
    for (x, z) in [(cx - 1, 5), (cx + 1, 5), (cx - 1, 15), (cx + 1, 15)] {
        s.put([x, 2, z], LIGHT);
    }

    // 正面检修门，带门框。
    s.fill([cx - 1, 1, 1], [cx + 1, 3, 1], Some(TRIM));
    s.fill([cx, 1, 1], [cx, 2, 1], Some(DOOR_STEEL));

    // 前沿冷水回水口与热水进水口，接现有冷却水回路。
    s.fill([6, 0, 0], [6, 0, 2], Some(CONCRETE));
    s.fill([14, 0, 0], [14, 0, 2], Some(CONCRETE));
    s.fill([6, 1, 1], [6, 1, 2], Some(PIPE));
    s.fill([14, 1, 1], [14, 1, 2], Some(PIPE));
    s.put([6, 1, 0], PORT_FLUID_OUT);
    s.put([14, 1, 0], PORT_FLUID_IN);
}

/// 循环水泵房（21×9×13）：封闭厂房外壳、三台卧式循环水泵机组、进出水总管与外部接口。
fn pump_house(s: &mut Sketch) {
    let (x0, x1, z0, z1, top) = (0, 20, 0, 12, 8);
    s.fill([x0, 0, z0], [x1, 0, z1], Some(CONCRETE));
    s.walls([x0, 1, z0], [x1, top - 1, z1], WALL);
    s.walls([x0, 1, z0], [x1, 2, z1], CONCRETE);
    s.walls([x0, 4, z0], [x1, 5, z1], GLASS);
    s.pillars([x0, 1, z0], [x1, top - 1, z1], 5);
    s.fill([x0, top, z0], [x1, top, z1], Some(ROOF));
    s.walls([x0, top, z0], [x1, top, z1], TRIM);
    s.put([6, top, 6], FAN);
    s.put([14, top, 6], FAN);

    // 三台卧式循环水泵，中间一排，前后通向吸水管与出水管。
    for cx in [5, 10, 15] {
        s.fill([cx - 1, 1, 5], [cx + 1, 1, 7], Some(SHELL_T3));
        s.fill([cx - 1, 2, 6], [cx + 1, 3, 6], Some(LINE_T1));
        s.put([cx - 1, 2, 6], COPPER);
        s.put([cx + 1, 2, 6], COPPER);
        s.put([cx - 1, 3, 6], COPPER);
        s.put([cx + 1, 3, 6], COPPER);
        // 后侧吸入支管与外墙进水口。
        s.fill([cx, 2, 1], [cx, 2, 5], Some(PIPE));
        s.put([cx, 2, 0], PORT_FLUID_IN);
        // 前侧压出支管接南侧总管。
        s.fill([cx, 2, 7], [cx, 2, 10], Some(PIPE));
        // 顶灯。
        s.put([cx, 7, 4], LIGHT);
        s.put([cx, 7, 8], LIGHT);
    }

    // 横贯泵房的进出水总管与东西两侧出水口。
    s.fill([5, 2, 2], [15, 2, 2], Some(PIPE));
    s.fill([1, 2, 10], [19, 2, 10], Some(PIPE));
    s.fill([1, 2, 6], [1, 2, 10], Some(PIPE));
    s.fill([19, 2, 6], [19, 2, 10], Some(PIPE));
    s.put([0, 2, 6], PORT_FLUID_OUT);
    s.put([20, 2, 6], PORT_FLUID_OUT);

    // 东墙供电口。
    s.put([20, 1, 2], PORT_ENERGY_T3);

    // 前墙正中卷帘门，3 宽 3 高。
    s.fill([8, 1, z1], [12, 4, z1], Some(TRIM));
    s.fill([9, 1, z1], [11, 3, z1], Some(SHUTTER));
}

/// 开关站（25×12×17）：硬化场地、围栏门禁、两套升压变压器间隔、绝缘子与连通的五档架空母线。
fn switchyard(s: &mut Sketch) {
    let (x0, x1, z0, z1) = (0, 24, 0, 16);
    s.fill([x0, 0, z0], [x1, 0, z1], Some(SLATE));
    s.walls([x0, 1, z0], [x1, 2, z1], RAIL);
    // 南侧检修门。
    s.fill([11, 1, z1], [11, 2, z1], Some(COLUMN));
    s.fill([13, 1, z1], [13, 2, z1], Some(COLUMN));
    s.fill([12, 1, z1], [12, 2, z1], Some(DOOR_STEEL));

    // 两套升压变压器间隔，中间留检修通道。
    for cx in [7, 17] {
        s.fill([cx - 2, 1, 6], [cx + 2, 3, 8], Some(LINE_T3));
        s.fill([cx - 3, 1, 7], [cx - 3, 3, 7], Some(SHELL_T3));
        s.fill([cx + 3, 1, 7], [cx + 3, 3, 7], Some(SHELL_T3));
        for dx in [-1, 1] {
            let x = cx + dx;
            s.fill([x, 4, 7], [x, 5, 7], Some(INSULATOR));
            s.fill([x, 6, 7], [x, 9, 7], Some(CABLE_T5));
            s.fill([x, 9, 1], [x, 9, 15], Some(CABLE_T5));
            // 北侧进出线缆垂直落到六档能量口。
            s.fill([x, 1, 1], [x, 8, 1], Some(CABLE_T5));
            s.put([x, 1, 0], PORT_ENERGY_T6);
        }
        // 前后两条母线架空桁架门型架。
        for z in [2, 14] {
            for dx in [-4, 4] {
                s.fill([cx + dx, 1, z], [cx + dx, 10, z], Some(COLUMN));
            }
            s.fill([cx - 4, 10, z], [cx + 4, 10, z], Some(TRUSS));
        }
    }

    // 两条横跨母线把左右两套间隔连成一张五档电缆网。
    s.fill([6, 9, 3], [18, 9, 3], Some(CABLE_T5));
    s.fill([6, 9, 13], [18, 9, 13], Some(CABLE_T5));

    // 中央照明立柱。
    s.fill([12, 1, 7], [12, 3, 7], Some(COLUMN));
    s.put([12, 4, 7], LIGHT);
}
