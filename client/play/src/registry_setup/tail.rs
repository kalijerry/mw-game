//! 追加在末尾的纯底座、活塞、制图与农耕方块登记，避免扰动既有方块编号。

use mw_world::Registry;

/// 依次登记附魔、主线、实用方块、箱型与执行器、制图、扩展信号、炼药、纯底座农耕、露营、唱片机、储物箱与放置矿方块。
pub(super) fn register_tail(registry: &mut Registry) -> Result<(), String> {
    // 铭刻附魔设施与典籍书架追加在末尾，不扰动既有方块编号。
    mw_sandbox::enchant::register_enchant_blocks(registry)?;
    mw_sandbox::mainline_blocks::register_mainline_blocks(registry)?;
    mw_sandbox::utility_blocks::register_utility_blocks(registry)?;
    crate::chests_kinds::register_tail_blocks(registry)?;
    mw_sandbox::cartography::register_cartography_blocks(registry)?;
    mw_circuit::register_extra_signal_blocks(registry)?;
    mw_sandbox::brewing::register_brewing_blocks(registry)?;
    mw_sandbox::farming_blocks::register_farming_blocks(registry)?;
    mw_sandbox::camping::register_camping_tail(registry)?;
    mw_sandbox::jukebox::register_jukebox_block(registry)?;
    mw_sandbox::storage_blocks::register_storage_blocks(registry)?;
    mw_sandbox::copper_golem::register_copper_golem_blocks(registry)?;
    mw_sandbox::building_ext::register_building_extensions(registry)?;
    mw_sandbox::deposit::register_placed_ores(registry)?;
    mw_sandbox::concrete::register_blocks(registry)?;
    mw_sandbox::cave_biomes::register_cave_biome_blocks(registry)?;
    Ok(())
}
