//! 单人世界的新建入口：世界由服务端建，建好直接归本地宿主。

use mw_network::authority::{create_world_with, NewWorldSpec};
use std::path::Path;

/// 在 `dir` 按 `spec` 建一个新世界并记为归本地宿主。`dir` 里已有世界、预设不认识或玩法包缺失时报错。
pub fn create(dir: &Path, spec: &NewWorldSpec) -> Result<(), String> {
    create_world_with(dir, spec).map_err(|e| format!("{e:#}"))?;
    if spec.creative {
        crate::save_cheats(dir, true).map_err(|e| e.to_string())?;
    }
    crate::mark_hosted(dir)
}
