//! 从 `inv` 拆出：`decode_server_inventory`、`adopt_server_selection`、`remote_select_cmd` 等。

use super::*;

/// 解码服务端发来的背包。物品键对不上或数据损坏时返回错误，调用方应保留原背包。
pub fn decode_server_inventory(items: &ItemRegistry, data: &[u8]) -> Result<PlayerInv, String> {
    mw_player_store::decode_inv(items, data).map_err(|e| e.to_string())
}

impl VoxelGame {
    /// 收到服务端背包后调用：手持格以服务端为准，之后只在本机改选时才发选格命令。
    pub fn adopt_server_selection(&mut self, selected: usize) {
        self.player.hotbar.select(selected);
        if let Some(edits) = &mut self.remote_edits {
            edits.sync.selected = Some(selected);
        }
    }

    /// 本机手持格与服务端不一致时给出选格命令。服务端背包未到之前不发。
    pub fn remote_select_cmd(&mut self) -> Option<RemoteCmd> {
        let now = self.player.hotbar.selected();
        let sync = &mut self.remote_edits.as_mut()?.sync;
        if sync.selected? == now {
            return None;
        }
        sync.selected = Some(now);
        Some(RemoteCmd::Inv {
            kind: 3,
            slot: u16::try_from(now).ok()?,
            slot2: 0,
            button: 0,
        })
    }

    /// 取走本帧攒下的使用类命令，按发生先后。
    pub fn remote_use_cmds(&mut self) -> Vec<RemoteCmd> {
        self.remote_edits
            .as_mut()
            .map(|e| std::mem::take(&mut e.sync.uses))
            .unwrap_or_default()
    }

    /// 玩家附近、近期没有请求过的掉落堆。同一堆在冷却内不重复发，服务端按先后决定归属。
    pub fn remote_pickups(&mut self, dt_ms: u32) -> Vec<RemoteCmd> {
        let center = self.player.body.pos + glam::DVec3::new(0., 0.9, 0.);
        let (Some(life), Some(edits)) = (&self.remote_life, &mut self.remote_edits) else {
            return Vec::new();
        };
        let asked = &mut edits.sync.asked;
        asked.retain(|id, left| {
            *left = left.saturating_sub(dt_ms);
            *left > 0 && life.drops.contains_key(id)
        });
        let mut out = Vec::new();
        for (id, (_, _, drop)) in &life.drops {
            let at = glam::DVec3::from_array(drop.pos);
            if at.distance(center) <= f64::from(NEAR_M.max(edits.sync.magnet))
                && !asked.contains_key(id)
            {
                asked.insert(*id, ASK_AGAIN_MS);
                out.push(RemoteCmd::Pickup { drop_id: *id });
            }
        }
        out
    }
}
