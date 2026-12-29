//! `mw_factory_host::arm_rules` 按各宿主实际登记判定电缆、物品管、流体管和传动轴连接臂的回归测试。

use mw_factory_host::arm_rules;
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, StateKind};
use std::collections::BTreeSet;

fn full_registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    mw_content::whole_machines::register_blocks(&mut reg).unwrap();
    let mut ensure = |name: &str, kind: Option<StateKind>| {
        if reg.lookup(name).is_none() {
            let def = BlockDef::solid(name, 1);
            match kind {
                Some(k) => reg.register_stateful(def, k).unwrap(),
                None => reg.register(def).unwrap(),
            };
        }
    };
    for name in mw_mod_structure::KILN_BLOCKS {
        ensure(name, None);
    }
    for name in [
        "base:stone",
        "base:chest",
        "base:chest_vacuum",
        "base:drawer_hub",
        "base:camera_probe",
        "base:contract_bench",
        "base:works_desk",
        "base:works_gate",
        "base:bulk_packer",
        "base:bulk_unpacker",
        "base:rail_substation",
        "base:rail_station",
        "base:launch_desk_t6",
        "base:plant_wall",
        "base:plant_filter_t1",
        "base:plant_hvac",
        "base:kiln_brick",
        "base:shell_t1",
        "base:workbench",
        "base:furnace",
    ] {
        ensure(name, None);
    }
    for name in [
        "base:dock_power",
        "base:dock_in",
        "base:dock_out",
        "base:dock_fluid_in",
        "base:dock_fluid_out",
    ] {
        ensure(name, Some(StateKind::Facing4));
    }
    reg
}

fn bits_of(rules: &mw_factory_host::ArmRules, reg: &Registry, name: &str) -> u8 {
    let id = reg.lookup(name).unwrap_or_else(|| panic!("missing {name}"));
    let has = |list: &[BlockId]| list.contains(&id);
    u8::from(has(&rules.cable))
        | (u8::from(has(&rules.item_pipe)) << 1)
        | (u8::from(has(&rules.fluid_pipe)) << 2)
        | (u8::from(has(&rules.drive)) << 3)
}

fn assert_no_dups(name: &str, list: &[BlockId]) {
    let unique: BTreeSet<BlockId> = list.iter().copied().collect();
    assert_eq!(unique.len(), list.len(), "{name} should be deduplicated");
}

#[test]
fn arm_rules_follow_every_host_registration() {
    let reg = full_registry();
    let rules = arm_rules(&reg).unwrap();
    assert_no_dups("drive", &rules.drive);
    assert_no_dups("cable", &rules.cable);
    assert_no_dups("item_pipe", &rules.item_pipe);
    assert_no_dups("fluid_pipe", &rules.fluid_pipe);

    // 位序：0 电缆，1 物品管，2 流体管，3 传动轴。
    let cases = [
        // 普通机器（按有无库存/液槽区分）
        ("base:press", 0b1011),
        ("base:assembler", 0b1011),
        ("base:electrolyzer_t1", 0b1101),
        ("base:water_pump_t1", 0b1101),
        ("base:still_t1", 0b1101),
        // 发电机、储能、水车风车与轴引擎
        ("base:generator", 0b0001),
        ("base:solar_panel_t1", 0b0001),
        ("base:battery", 0b1001),
        ("base:waterwheel_t0", 0b1001),
        ("base:wind_hub", 0b1001),
        ("base:gas_generator_t1", 0b1101),
        ("base:steam_engine_t0", 0b1100),
        ("base:overshot_wheel", 0b1000),
        // 电缆系辅助方块（开关/断路器/表/变压器/母线端/换流站/充电口/变流柜/逆变站）
        ("base:grid_switch", 0b0001),
        ("base:zone_breaker", 0b0001),
        ("base:grid_meter", 0b0001),
        ("base:transformer_t1", 0b0001),
        ("base:busbar_terminal_t1", 0b0001),
        ("base:remote_station", 0b0001),
        ("base:converter_station_t3", 0b0001),
        ("base:rectifier_si", 0b0001),
        ("base:central_inverter", 0b0001),
        ("base:dock_power", 0b0001),
        ("base:dock_power:east", 0b0001),
        // 箱体、联柜器、吸物箱、储罐与载具对接口
        ("base:chest", 0b0010),
        ("base:chest_copper", 0b0010),
        ("base:drawer_hub", 0b0010),
        ("base:chest_vacuum", 0b0000),
        ("base:dock_in", 0b0010),
        ("base:dock_out:east", 0b0010),
        ("base:tank", 0b0100),
        ("base:dock_fluid_in", 0b0100),
        ("base:dock_fluid_out:east", 0b0100),
        // 冶炼、窑体、大型发电与工艺结构（含 PR #6292 样例控制器）
        ("base:smelting_furnace_t1", 0b1001),
        ("base:kiln_port", 0b1001),
        ("base:port_energy_t1", 0b1001),
        ("base:port_item_in", 0b1010),
        ("base:port_item_out", 0b1010),
        ("base:port_supply", 0b1010),
        ("base:port_exhaust", 0b1010),
        ("base:port_fluid_in_t1", 0b1100),
        ("base:port_fluid_out_t1", 0b1100),
        ("base:process_sample_ctrl", 0b1110),
        ("base:turbine_controller_t3", 0b1000),
        ("base:fission_steam_port_t3", 0b1100),
        // 储能阵列、抽水蓄能、河坝水电
        ("base:pump_unit_t2", 0b0001),
        ("base:turbine_unit_t2", 0b0001),
        // 终局、热线、密压、量子
        ("base:particle_collector", 0b1011),
        ("base:warp_gate_core", 0b1011),
        ("base:gravity_press", 0b1011),
        ("base:bulk_drill_t1", 0b1011),
        ("base:heavy_target_station", 0b1011),
        ("base:dense_press", 0b1011),
        ("base:constraint_furnace", 0b1011),
        ("base:quantum_cabinet", 0b1011),
        ("base:quantum_annealer", 0b1011),
        ("base:resolver_sample_port", 0b1010),
        ("base:resolver_medium_in", 0b1100),
        ("base:catalyst_forge_item_in", 0b1010),
        ("base:catalyst_forge_catalyst_in", 0b1100),
        ("base:star_forge_item_in", 0b1010),
        ("base:star_forge_fluid_in", 0b1100),
        // `CameraLoads` 宿主：探头、合同、立库、发射场、铁路、港口、天梯、统筹
        ("base:camera_probe", 0b0001),
        ("base:contract_desk", 0b1011),
        ("base:contract_bench", 0b0001),
        ("base:contract_site", 0b1011),
        ("base:warehouse_desk_t4", 0b1011),
        ("base:launch_desk_t6", 0b0001),
        ("base:launch_pad_t6", 0b1010),
        ("base:crawler_dock_t6", 0b1010),
        ("base:rail_substation", 0b0001),
        ("base:rail_station", 0b1110),
        ("base:dock_office_t4", 0b1011),
        ("base:tether_anchor_t6", 0b1011),
        ("base:works_desk", 0b0001),
        ("base:bulk_packer", 0b0001),
        ("base:bulk_unpacker", 0b0001),
        ("base:works_gate", 0b0000),
        // 不应伸臂的壳方块、非电网母线/滤波/散热器与家具
        ("base:gearbox", 0b1000),
        ("base:plant_wall", 0b0000),
        ("base:plant_filter_t1", 0b0000),
        ("base:plant_hvac", 0b0000),
        ("base:mine_fan", 0b0000),
        ("base:cooling_rack", 0b0000),
        ("base:kiln_brick", 0b0000),
        ("base:shell_t1", 0b0000),
        ("base:workbench", 0b0000),
        ("base:furnace", 0b0000),
        ("base:stone", 0b0000),
        ("base:busbar_t4", 0b0000),
        ("base:dc_line", 0b0000),
        ("base:harmonic_filter", 0b0000),
        ("base:air_radiator", 0b0000),
        ("base:water_cooler", 0b0000),
        ("base:solar_inverter", 0b0000),
    ];

    for (name, want) in cases {
        let got = bits_of(&rules, &reg, name);
        assert_eq!(
            got, want,
            "{name}: got {got:04b}, want {want:04b} (drive/fluid/item/cable)"
        );
    }
}
