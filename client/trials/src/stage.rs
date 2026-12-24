//! 按场景表现搭一份存档。

use crate::{find, Scene};
use std::path::Path;

/// 在 `dir` 里现搭场景 `id` 的存档；目录里原有的内容会被删掉，所以只能给试玩专用目录。
pub fn build(id: &str, dir: &Path) -> Result<(), String> {
    let trial = find(id).ok_or_else(|| format!("没有试玩场景 {id}"))?;
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    match trial.scene {
        Scene::Vista(vista) => mw_showcase::vista::build(vista, dir),
        Scene::Hosted(hosted) => crate::hosted::build(hosted, dir),
        Scene::Hall(id, _) => crate::hosted::build_hall(id, dir),
    }
}
