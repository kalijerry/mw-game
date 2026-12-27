//! 联机村民：请来、买卖、送走只发命令，由服务端裁决；村庄记录由服务端发来。

use super::RemoteCmd;
use crate::survival::{Mode, Survival};
use crate::village::{INVITE_ITEM, VILLAGER_KIND};
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput as PlayerOutput, UseAction};
use mw_world::Coord;

/// 命令里的操作号，与服务端一致。
const INVITE: u8 = 0;
const TRADE: u8 = 1;
const DISMISS: u8 = 2;

impl VoxelGame {
    fn push_village(&mut self, op: u8, id: u64, pos_mm: [Coord; 3], offer: &str) {
        self.push_remote_use(RemoteCmd::Village {
            op,
            id,
            pos_mm,
            offer: offer.to_owned(),
        });
    }

    /// 联机时把一手买卖发给服务端；单机返回假。
    pub(crate) fn send_trade(&mut self, id: u64, offer: &str) -> bool {
        if self.remote_edits.is_none() {
            return false;
        }
        self.push_village(TRADE, id, [0; 3], offer);
        true
    }

    /// 收到服务端的村庄记录。读不出时保留原来的。
    pub fn adopt_village(&mut self, data: &[u8]) {
        match mw_village::VillageState::decode(data) {
            Ok(state) => self.dim.village = state,
            Err(e) => eprintln!("服务端的村庄读不出：{e}"),
        }
    }

    /// 对着村民按键是交易或送走；手持邀请函右键普通方块（或潜行右键）是请来。返回这次按键是否已有去处。
    pub(crate) fn pick_remote_villager(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let dir = self.player.look.direction().to_array();
        let aimed = self
            .hit_actor(out.camera.eye.to_array(), dir, self.player.cfg.reach)
            .filter(|h| h.kind_name == VILLAGER_KIND)
            .filter(|h| out.target.is_none_or(|bt| bt.distance > h.distance));
        if let Some(hit) = aimed {
            if input.use_pressed {
                self.utility.trading = Some(hit.id);
                return true;
            }
            let creative = survival.is_some_and(|s| s.mode == Mode::Creative);
            if input.attack_held && creative && self.attack_cooldown_ms == 0 {
                self.push_village(DISMISS, hit.id, [0; 3], "");
                self.attack_cooldown_ms = crate::remote::attack::MELEE_COOLDOWN_MS;
            }
            return false;
        }
        let holding = survival.is_some_and(|s| {
            s.inv
                .held()
                .is_some_and(|h| s.items.get(h.item).key == INVITE_ITEM)
        });
        // 指着能用的方块（机器、箱子）时右键归那个方块：请柬也是配方原料，要能放进组装机。
        // 潜行右键仍然是请来。
        if matches!(out.action, Some(UseAction::Use(_))) {
            return false;
        }
        let Some(hit) = out.target.filter(|_| input.use_pressed && holding) else {
            return false;
        };
        let c = hit.cell + hit.normal;
        let pos_mm = [c.x * 1000 + 500, c.y * 1000, c.z * 1000 + 500];
        self.push_village(INVITE, 0, pos_mm, "");
        true
    }
}
