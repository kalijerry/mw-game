//! 飞机厂：铝板拉成蒙皮，铆成机身段，喷漆、合拢，装上机翼、发动机和航电，试过车才下线。数值都是暂定。
//!
//! 电气时代的厂（四档）。喷漆有气味，所以要排风；不要求洁净度。
//! 合拢用多少机身段、总装装哪些部件，由 [`Uses`] 从飞机图纸现算，下线的就是能飞的整机。
//! 机翼、尾舵、螺旋桨和陀螺仪厂里自己做；发动机、车轮、核心由汽车厂供应，手工做的也收。
//! 五档换一种工艺：碳纤维铺成整段筒身，进热压罐固化，不用蒙皮也不用铆，出来的机身段和铆的通用。

use mw_mod_plant::Module;
use mw_plant_hall::{Capability, Need, Per};

use super::assembly::Uses;
use super::{Plant, Step};

/// 每台排风扇管这么多格内部空间。机库高大，和造船厂一样宽松。
const CELLS_PER_FAN: u64 = 8000;
/// 下线的飞机。
const PLANE: &str = "plane";
/// 下线的飞艇。
const AIRSHIP: &str = "airship";
/// 送去合拢的机身段。
const SECTION: &str = "fuselage_painted";

/// 要搬板子、吊机身的工位用齐三种配套。
const FED: &[Module] = &[Module::Control, Module::Power, Module::Loader];
/// 只要电和控制的工位。
const WIRED: &[Module] = &[Module::Control, Module::Power];

/// 各行共有的部分：四档设备，一种方块一种配方。
const STEP: Step = Step {
    tier: 4,
    modules: WIRED,
    ..Step::EMPTY
};

pub(super) const PLANT: Plant = Plant {
    name: "air",
    terminal: "plant_terminal_air",
    clean: 0,
    needs: &[Need {
        capability: Capability::Exhaust,
        amount: 1,
        per: Per::Cells(CELLS_PER_FAN),
    }],
    // 每行都是一个工位的数。机翼架、对接台和总装机位各两个，其余各一个，就是一条配平的线：40 秒一架。
    steps: &[
        Step {
            block: "air_stretcher_t4",
            inputs: &[("plate_aluminum", 8)],
            outputs: &[("aero_skin", 8)],
            ms: 4_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        Step {
            block: "air_riveter_t4",
            inputs: &[("aero_skin", 8), ("rod_aluminum", 4)],
            outputs: &[("fuselage_section", 4)],
            ms: 12_000,
            power: 45,
            modules: FED,
            ..STEP
        },
        Step {
            block: "air_wing_jig_t4",
            inputs: &[("aero_skin", 4), ("rod_aluminum", 2)],
            outputs: &[("vehicle_wing", 12)],
            ms: 8_000,
            power: 30,
            ..STEP
        },
        Step {
            block: "air_tail_jig_t4",
            inputs: &[("aero_skin", 2), ("rod_aluminum", 1)],
            outputs: &[("vehicle_fin", 6)],
            ms: 16_000,
            power: 20,
            ..STEP
        },
        Step {
            block: "air_prop_mill_t4",
            inputs: &[("plate_aluminum", 4)],
            outputs: &[("vehicle_propeller", 1)],
            ms: 24_000,
            power: 40,
            ..STEP
        },
        Step {
            block: "air_gyro_bench_t4",
            inputs: &[("gear_aluminum", 2), ("circuit", 1), ("copper_plate", 2)],
            outputs: &[("vehicle_gyro", 1)],
            ms: 24_000,
            power: 20,
            ..STEP
        },
        // 喷完在同一间里烘干。
        Step {
            block: "air_sprayer_t4",
            inputs: &[("fuselage_section", 4), ("paint_white", 1)],
            outputs: &[(SECTION, 4)],
            ms: 8_000,
            power: 50,
            ..STEP
        },
        Step {
            block: "air_joiner_t4",
            vehicle: (PLANE, Uses::Hull(SECTION)),
            outputs: &[("airframe_joined", 1)],
            ms: 80_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        Step {
            block: "air_final_t4",
            inputs: &[("airframe_joined", 1)],
            vehicle: (PLANE, Uses::Fittings),
            outputs: &[("plane_untested", 1)],
            ms: 80_000,
            power: 40,
            modules: FED,
            ..STEP
        },
        // 拴住机尾开足马力试一遍，过了才算飞机。
        Step {
            block: "air_test_stand_t4",
            inputs: &[("plane_untested", 1)],
            outputs: &[("vehicle_kit_plane", 1)],
            ms: 40_000,
            power: 100,
            ..STEP
        },
        // 飞艇：气囊布成批缝制涂胶，吊舱用同样的机身段，全部件在系留吊架上一次装齐。
        // 不用机翼和试车，慢在气囊上；同一条机身线，做飞机还是做飞艇由摆哪种工位决定。
        Step {
            block: "air_gasbag_t4",
            inputs: &[("cloth_white", 8), ("resin", 1)],
            outputs: &[("vehicle_envelope", 40)],
            ms: 8_000,
            power: 30,
            ..STEP
        },
        Step {
            block: "air_mooring_t4",
            vehicle: (AIRSHIP, Uses::Whole(SECTION)),
            outputs: &[("vehicle_kit_airship", 1)],
            ms: 120_000,
            power: 60,
            modules: FED,
            ..STEP
        },
        // 五档：碳纤维筒身，用料换成塑料和树脂。
        Step {
            block: "air_carbonizer_t5",
            tier: 5,
            inputs: &[("plate_plastic", 4)],
            outputs: &[("carbon_tow", 8)],
            ms: 8_000,
            power: 200,
            ..STEP
        },
        Step {
            block: "air_layup_t5",
            tier: 5,
            inputs: &[("carbon_tow", 8), ("resin", 2)],
            outputs: &[("composite_green", 4)],
            ms: 8_000,
            power: 80,
            modules: FED,
            ..STEP
        },
        Step {
            block: "air_autoclave_t5",
            tier: 5,
            inputs: &[("composite_green", 8)],
            outputs: &[("fuselage_section", 8)],
            ms: 16_000,
            power: 150,
            ..STEP
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::PLANT;
    use std::collections::BTreeSet;

    /// 下线的就是图纸对应的整机；图纸要的部件里，只有这几样要从外面运来。
    #[test]
    fn the_plant_makes_all_but_engine_core_wheels_glass_and_burner() {
        let made = PLANT.steps.iter().flat_map(|s| s.outputs).map(|o| o.0);
        let made: BTreeSet<_> = made.collect();
        for kit in ["plane", "airship"] {
            assert!(made.contains(mw_vehicle_plan::item_of(kit).as_str()));
        }
        let lines = PLANT.steps.iter().filter(|s| !s.vehicle.0.is_empty());
        let wanted: BTreeSet<_> = lines
            .flat_map(|s| s.vehicle.1.goods(s.vehicle.0).unwrap())
            .map(|g| g.0)
            .filter(|key| !made.contains(key))
            .collect();
        let bought = [
            "glass",
            "vehicle_burner",
            "vehicle_core",
            "vehicle_engine",
            "vehicle_wheel",
        ];
        assert_eq!(wanted, BTreeSet::from(bought));
    }
}
