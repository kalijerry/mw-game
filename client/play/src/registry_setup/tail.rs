//! 追加在末尾的纯底座、活塞与农耕方块登记，避免扰动既有方块编号。

use mw_world::Registry;

/// 依次登记附魔、主线、实用方块、万象仪、活塞、纯底座农耕与放置矿方块。
pub(super) fn register_tail(registry: &mut Registry) -> Result<(), String> {
    // 铭刻附魔设施与典籍书架追加在末尾，不扰动既有方块编号。
    mw_sandbox::enchant::register_enchant_blocks(registry)?;
    mw_sandbox::mainline_blocks::register_mainline_blocks(registry)?;
    mw_sandbox::utility_blocks::register_utility_blocks(registry)?;
    mw_sandbox::omni::register_omni_block(registry)?;
    mw_circuit::register_piston_blocks(registry)?;
    mw_sandbox::farming_blocks::register_farming_blocks(registry)?;
    mw_sandbox::deposit::register_placed_ores(registry)?;
    Ok(())
}
