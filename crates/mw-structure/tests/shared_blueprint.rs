//! 大蓝图在进程里只建一份且按需展开，编号不同的方块表各认各的。

use mw_structure::gyro_forge_blueprint::{gyro_forge_blueprint, GYRO_FORGE_CONTROLLER};
use mw_structure::star_forge_blueprint::{star_forge_blueprint, STAR_FORGE_CONTROLLER};
use mw_structure::{SharedBlueprint, Structures};
use mw_world::{BlockDef, BlockRegistry, Registry};

fn giant_registry(extra: Option<&str>) -> Registry {
    let mut blocks = Registry::new();
    if let Some(name) = extra {
        blocks.register(BlockDef::solid(name, 1)).unwrap();
    }
    let full = mw_packs_dummy_names();
    for name in full {
        if blocks.lookup(name).is_none() {
            blocks.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    blocks
}

fn mw_packs_dummy_names() -> Vec<&'static str> {
    // 使用真实蓝图解析所需的方块名集合。
    [
        STAR_FORGE_CONTROLLER,
        GYRO_FORGE_CONTROLLER,
        "base:deco_vault_pillar",
        "base:deco_stellar_alloy_block",
        "base:deco_stellar_alloy_grate",
        "base:deco_star_ceramic_block",
        "base:deco_star_ceramic_brick",
        "base:deco_star_ceramic_pillar",
        "base:deco_star_forge_catwalk",
        "base:line_casing_t5",
        "base:deco_vault_plinth",
        "base:deco_void_glass_block",
        "base:deco_star_lamp",
        "base:deco_resolver_ring_lamp",
        "base:fence_steel",
        "base:stone_slab",
        "base:deco_star_forge_sun_model",
        "base:star_forge_core",
        "base:star_forge_core_shell",
        "base:star_forge_module_socket",
        "base:star_forge_ignitor",
        "base:star_forge_burn_console",
        "base:star_forge_upgrade_console",
        "base:star_forge_fuel_port",
        "base:star_forge_item_in",
        "base:star_forge_item_out",
        "base:star_forge_hot_out",
        "base:star_forge_fluid_in",
        "base:star_forge_molten_out",
        "base:star_forge_plasma_out",
        "base:star_forge_energy_port_t6",
        "base:star_forge_energy_port_t7",
        "base:star_forge_smelt_bay",
        "base:star_forge_molten_bay",
        "base:star_forge_plasma_bay",
        "base:star_forge_final_bay",
        "base:deco_primal_alloy_block",
        "base:catalyst_forge_coil_t6",
        "base:catalyst_forge_coil_t7",
        "base:catalyst_converge_array",
        "base:catalyst_forge_item_in",
        "base:catalyst_forge_item_out",
        "base:catalyst_forge_catalyst_in",
        "base:catalyst_forge_residue_out",
        "base:catalyst_forge_energy_port_t6",
        "base:catalyst_forge_energy_port_t7",
    ]
    .into_iter()
    .collect()
}

#[test]
fn a_block_table_without_the_blocks_gets_no_giants() {
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid(GYRO_FORGE_CONTROLLER, 1))
        .unwrap();
    assert!(SharedBlueprint::giants(&blocks).is_empty());
}

#[test]
fn lazy_giants_register_controllers_and_share_once_loaded() {
    let reg_a = giant_registry(None);
    let reg_b = giant_registry(Some("base:offset_block"));
    assert!(star_forge_blueprint(&reg_a).is_some());
    assert!(gyro_forge_blueprint(&reg_a).is_some());

    let (mut s1, mut s2, mut s3) = (
        Structures::default(),
        Structures::default(),
        Structures::default(),
    );
    for g in SharedBlueprint::giants(&reg_a) {
        s1.add_shared(g);
    }
    for g in SharedBlueprint::giants(&reg_a) {
        s2.add_shared(g);
    }
    for g in SharedBlueprint::giants(&reg_b) {
        s3.add_shared(g);
    }
    let star_a = reg_a.lookup(STAR_FORGE_CONTROLLER).unwrap();
    let gyro_a = reg_a.lookup(GYRO_FORGE_CONTROLLER).unwrap();
    let star_b = reg_b.lookup(STAR_FORGE_CONTROLLER).unwrap();
    assert!(s1.is_controller(star_a));
    assert!(s1.is_controller(gyro_a));
    assert!(s3.is_controller(star_b));

    let (bp1, bp2, bp3) = (
        s1.blueprint_by(star_a).unwrap(),
        s2.blueprint_by(star_a).unwrap(),
        s3.blueprint_by(star_b).unwrap(),
    );
    assert!(std::ptr::eq(bp1, bp2));
    assert!(!std::ptr::eq(bp1, bp3));
    assert_eq!(bp1.id, "base:star_forge");
    assert_eq!(bp3.id, "base:star_forge");
}
