//! 终局各站点实际登记的电网端子方块与无供电口方块，供连接臂规则按登记取舍。

use crate::{COLLECTOR_BLOCK, DRILL_BLOCKS, GRAVITY_PRESS, WARP_GATE_CORE};
use mw_structure::{
    catalyst_forge_blueprint as cat, resolver_blueprint as res, vault_blueprint as vault,
};
use mw_world::{BlockId, BlockRegistry};

fn push_variants(blocks: &dyn BlockRegistry, name: &str, out: &mut Vec<BlockId>) {
    let Some(first) = blocks.lookup(name) else {
        return;
    };
    let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
    out.extend((0..u32::from(turns)).map(|i| BlockId(first.0 + i)));
}

/// 终局各站点登记为电网端子的方块（含储能塔、解析炉与催化熔炉的能量口）。
pub fn terminal_blocks(blocks: &dyn BlockRegistry) -> Vec<BlockId> {
    let mut out = Vec::new();
    for name in [COLLECTOR_BLOCK, WARP_GATE_CORE, GRAVITY_PRESS] {
        push_variants(blocks, name, &mut out);
    }
    for name in DRILL_BLOCKS {
        push_variants(blocks, name, &mut out);
    }
    for tier in vault::VAULT_PORT_TIERS {
        push_variants(blocks, &vault::vault_port_name(tier), &mut out);
    }
    for level in res::RESOLVER_LEVELS {
        push_variants(blocks, &res::resolver_port_name(level), &mut out);
    }
    for tier in [6, 7] {
        push_variants(blocks, &cat::catalyst_energy_port_name(tier), &mut out);
    }
    out
}

/// 终局多方块结构里只接物品或流体管线、不直接接电缆的口方块。
pub fn hatch_blocks(blocks: &dyn BlockRegistry) -> Vec<BlockId> {
    let mut out = Vec::new();
    for name in [
        res::RESOLVER_SAMPLE_PORT,
        res::RESOLVER_OUTPUT_PORT,
        res::RESOLVER_MEDIUM_IN,
        res::RESOLVER_MEDIUM_OUT,
        cat::CATALYST_ITEM_IN,
        cat::CATALYST_ITEM_OUT,
        cat::CATALYST_FLUID_IN,
        cat::CATALYST_RESIDUE_OUT,
        "base:star_forge_fuel_port",
        "base:star_forge_item_in",
        "base:star_forge_hot_out",
        "base:star_forge_fluid_in",
        "base:star_forge_molten_out",
        "base:star_forge_plasma_out",
    ] {
        push_variants(blocks, name, &mut out);
    }
    out
}
