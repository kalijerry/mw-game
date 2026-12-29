//! 联机/本地宿主共用的生物召唤卵右键入口：把命中的水面或方块面发给服务端裁决。

use super::RemoteCmd;
use crate::bucket_use::first_fluid;
use crate::game::VoxelGame;
use crate::game_edit::face_of;
use crate::survival::Survival;
use mw_packs::spawn_eggs::kind_for_item;
use mw_player::{FrameInput, FrameOutput};
use mw_world::BlockRegistry;

impl VoxelGame {
    /// 本帧右键且手持生物召唤卵时发一条使用命令。返回这次右键是否已交给召唤卵处理。
    pub(crate) fn pick_remote_spawn_egg(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let Some(s) = survival.filter(|_| input.use_pressed) else {
            return false;
        };
        let Some(held) = s.inv.held() else {
            return false;
        };
        let key = s.items.get(held.item).key.as_str();
        if kind_for_item(key).is_none() {
            return false;
        }
        let eye = out.camera.eye.to_array();
        let dir = self.player().look.direction().to_array();
        let is_water = |pos| {
            self.block(pos)
                .and_then(|id| self.registry().def(id))
                .is_some_and(|d| d.name.starts_with("base:water"))
        };
        let cmd = match first_fluid(self, eye, dir).filter(|&(p, _)| is_water(p)) {
            Some((water, _)) => RemoteCmd::Bucket {
                pos: [water.x, water.y, water.z],
                face: 2,
            },
            None => {
                let Some((hit, face)) = out.target.and_then(|h| Some((h, face_of(h.normal)?)))
                else {
                    return false;
                };
                RemoteCmd::Bucket {
                    pos: hit.cell.to_array(),
                    face,
                }
            }
        };
        self.push_remote_use(cmd);
        true
    }
}
