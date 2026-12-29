//! 建材质包机器造型形状库，拆自 `rig_stands` 以控制单文件行数。

use crate::game::VoxelGame;
use mw_scene::voxel::rig::crowd::Crowd;

impl VoxelGame {
    /// 建材质包里机器造型的形状库；没有造型时为空。建一次要一两秒，返回的活要放到别的线程上做。
    pub fn rig_crowd(&self) -> Option<impl FnOnce() -> Crowd + Send + 'static> {
        if self.models.rigs.is_empty() {
            return None;
        }
        let slots = self.tile_names().into_iter().map(|(i, n)| (n, i)).collect();
        let rigs = self.models.rigs.clone();
        Some(move || rigs.crowd(&slots))
    }
}
