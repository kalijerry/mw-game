//! 联机拿谐导棒、棒头、预设卡或整体搬迁器右键：充谐、装棒头、修补、点机械臂、搬机器。交服务端结算。

use super::RemoteCmd;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::Hit;
use mw_sandbox::mover;
use mw_sandbox::wand::{is_wand_item, wand, Focus};
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 返回这次右键是否已经作为手持谐导棒的用法发给服务端。
    pub(crate) fn pick_remote_wand(
        &mut self,
        pressed: bool,
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let (Some(hit), Some(s), true) = (target, survival, pressed) else {
            return false;
        };
        let Some(held) = s.inv.held() else {
            return false;
        };
        let key = &s.items.get(held.item).key;
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let Some(def) = self.block(pos).and_then(|id| self.registry.def(id)) else {
            return false;
        };
        // 预设卡点机械臂交给服务端，不开页面。
        #[cfg(feature = "factory")]
        if mw_sandbox::layout_card::is_card(key) && mw_packs::is_arm_block(&def.name) {
            self.push_remote_use(RemoteCmd::ToolUse {
                pos: [pos.x, pos.y, pos.z],
            });
            return true;
        }
        // 整体搬迁器：装着机器时点哪一面就放到哪一面外；空着时点能打开的设备是整台拿走。
        if mover::is_mover(key) {
            let cmd = if mover::load(s.items, held).is_some() {
                let Some(face) = crate::game_edit::face_of(hit.normal) else {
                    return false;
                };
                RemoteCmd::Bucket {
                    pos: hit.cell.to_array(),
                    face,
                }
            } else {
                let takes = !def.name.starts_with("base:chest")
                    && !def.name.starts_with("base:furnace")
                    && self
                        .block(pos)
                        .is_some_and(|id| self.registry.is_usable(id));
                if !takes {
                    return false;
                }
                RemoteCmd::ToolUse {
                    pos: [pos.x, pos.y, pos.z],
                }
            };
            self.push_remote_use(cmd);
            return true;
        }
        if !is_wand_item(key) {
            return false;
        }
        let charger = def.name == "base:essence_charger";
        // 修补只在点普通方块时用，箱子、机器照常打开。
        let mends = wand(s.items, held).is_some_and(|(_, w)| w.focus == Some(Focus::Mend))
            && !self
                .block(pos)
                .is_some_and(|id| self.registry.is_usable(id));
        // 搬运棒头点箱子交给服务端，不开箱。
        let gathers = wand(s.items, held).is_some_and(|(_, w)| w.focus == Some(Focus::Gather))
            && def.name.starts_with("base:chest");
        // 照明、换位、铺设棒头同样只点普通方块。
        let builds = |f| matches!(f, Focus::Light | Focus::Swap | Focus::Fill);
        let lights = wand(s.items, held).is_some_and(|(_, w)| w.focus.is_some_and(builds))
            && !self
                .block(pos)
                .is_some_and(|id| self.registry.is_usable(id));
        if !charger && !mends && !gathers && !lights {
            return false;
        }
        self.push_remote_use(RemoteCmd::ToolUse {
            pos: [pos.x, pos.y, pos.z],
        });
        true
    }
}
