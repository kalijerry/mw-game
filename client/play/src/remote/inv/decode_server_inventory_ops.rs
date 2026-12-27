//! 从 `inv` 拆出：`decode_server_inventory`、`adopt_server_selection`、`remote_select_cmd` 等。

use super::*;
use glam::DVec3;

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
        self.remote_pickups_limited(dt_ms, usize::MAX)
    }

    /// 按掉落编号轮流挑选至多 `limit` 堆。没有额度时只更新冷却。
    pub fn remote_pickups_limited(&mut self, dt_ms: u32, limit: usize) -> Vec<RemoteCmd> {
        let Some(life) = &self.remote_life else {
            return Vec::new();
        };
        let deck = if limit > 0 && !life.drop_meta.is_empty() {
            self.deck_pose()
        } else {
            None
        };
        let Some(edits) = &mut self.remote_edits else {
            return Vec::new();
        };
        let (space, feet) = match deck {
            Some(d) => (Some(d.space), DVec3::from_array(d.feet.map(f64::from))),
            None => (None, self.player.body.pos),
        };
        edits
            .sync
            .pickups(life, self.dims.active().as_str(), space, feet, dt_ms, limit)
    }
}

impl Sync {
    pub(in crate::remote) fn pickups(
        &mut self,
        life: &crate::remote_life::RemoteLife,
        dim: &str,
        space: Option<u32>,
        feet: DVec3,
        dt_ms: u32,
        limit: usize,
    ) -> Vec<RemoteCmd> {
        let drops = &life.drop_meta;
        self.asked.retain(|id, left| {
            *left = left.saturating_sub(dt_ms);
            *left > 0 && drops.contains_key(id)
        });
        if limit == 0 || drops.is_empty() {
            return Vec::new();
        }
        // 载具或大环上的脚底与掉落都用舱内坐标，避免用两次不同姿态下的外层位置算距离。
        let frame = space.map(|id| mw_mod_drops::DropLocation::in_space(dim, id).frame);
        let frame = frame.as_deref().unwrap_or(mw_mod_drops::DEFAULT_FRAME);
        let center = feet + DVec3::new(0., 0.9, 0.);
        let start = if limit == usize::MAX {
            0
        } else {
            self.next_pickup
        };
        let mut out = Vec::new();
        for (&id, drop) in drops.range(start..).chain(drops.range(..start)) {
            if drop.dim != dim || drop.space_id != space || drop.frame != frame {
                continue;
            }
            let Some(pull) = self.bag.pull(drop.drop.item) else {
                continue;
            };
            let magnet = self.magnet.max(pull);
            let near = f64::from(NEAR_M.max(magnet));
            let reach = f64::from(mw_actions::reach::PICKUP_REACH.max(magnet));
            let at = DVec3::from_array(drop.local_pos_mm.map(|v| v as f64 / 1_000.));
            if at.distance(center) <= near
                && at.distance(feet) <= reach
                && !self.asked.contains_key(&id)
            {
                self.asked.insert(id, ASK_AGAIN_MS);
                out.push(RemoteCmd::Pickup { drop_id: id });
                if limit != usize::MAX {
                    self.next_pickup = id.wrapping_add(1);
                }
                if out.len() == limit {
                    break;
                }
            }
        }
        out
    }
}
