//! 玩法包方块收尾：有窗口的方块一律可右键使用。
//!
//! 分片里的方块是按占位整格方块登记的，默认不可使用；单机只对可使用的方块处理右键，
//! 不补这一步，控制器和料口即使有窗口也打不开。

use crate::site_page::unfaced;
use mw_world::Registry;
use std::collections::BTreeSet;

/// 装配层收尾：把有窗口的方块（含各朝向）标为可右键使用。
pub fn mark_windows(registry: &mut Registry) -> Result<(), String> {
    let machines: BTreeSet<String> = mw_content::shell_window_blocks()
        .map_err(|e| e.0)?
        .into_iter()
        .chain([
            "base:particle_array_controller".into(),
            "base:particle_array_output".into(),
        ])
        .collect();
    registry.mark_usable(|name| {
        name == crate::GRINDSTONE || machines.contains(unfaced(name)) || crate::has_site_page(name)
    });
    Ok(())
}
