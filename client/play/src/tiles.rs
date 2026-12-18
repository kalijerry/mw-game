//! 方块和贴图名对应的渲染器槽位，供启动渲染器时登记。

use crate::game::VoxelGame;
use mw_scene::voxel::world_mesh::block_slots;

impl VoxelGame {
    /// 可见方块和各面的驻留槽位，交给材质包生成纹理数组。
    pub fn tile_blocks(&self) -> Vec<(String, [u16; 6])> {
        self.slots.blocks(&block_slots(&*self.registry))
    }

    /// 模型盒子面用到的贴图：驻留槽位和资源包里的贴图名。
    pub fn tile_names(&self) -> Vec<(u16, String)> {
        let slot = |id| self.slots.slot(id);
        self.models
            .textures()
            .map(|(id, n)| (slot(id), n.to_string()))
            .collect()
    }
}
