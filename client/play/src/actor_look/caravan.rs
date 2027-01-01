//! 驮兽的饰毯换色：毯子是造型里的 `accent` 那张贴图，按到访记录换成对应颜色。

use crate::game::VoxelGame;
use mw_scene::voxel::creature::CreatureSkin;
use mw_village::BLANKET_COLORS;

/// `accent` 在六张贴图里的下标。
const BLANKET_SLOT: usize = 4;

impl VoxelGame {
    /// 每种饰毯颜色一套外观；内容包缺某张毯子贴图时那一色保持原样。
    pub(super) fn blanket_skins(&self, base: &CreatureSkin) -> [CreatureSkin; BLANKET_COLORS] {
        std::array::from_fn(|n| {
            let mut skin = base.clone();
            let name = format!("base:creature_pack_beast_blanket_{n}");
            if let Some(id) = self.models.icon_id(&name) {
                skin.tiles[BLANKET_SLOT] = self.slots.slot(id);
            }
            skin
        })
    }

    /// 这只驮兽披哪一色：跟商人来的按到访记录，其余按编号轮着来。
    pub(super) fn blanket_of(&self, id: u64) -> usize {
        let visit = self.dim.village.wandering.active();
        let listed = visit.and_then(|v| {
            let slot = v.escorts.iter().position(|&e| e == id)?;
            Some(usize::from(v.blanket_colors[slot]))
        });
        listed.unwrap_or((id % BLANKET_COLORS as u64) as usize) % BLANKET_COLORS
    }
}
