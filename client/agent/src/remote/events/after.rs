//! 从 `events` 拆出：`after`、`attach_json`、`attach_meta` 等。

use super::*;

/// 当处于远端联机模式时向状态 JSON 附加连接、在线名单与可见玩家位姿。
pub(crate) fn attach_meta(s: &Session, v: &mut Value) {
    if let Some(remote) = s.host.remote() {
        remote.attach_json(v);
    }
}

/// 返回联机会话生命周期命令的工具 Schema。
pub(crate) fn remote_tool_schemas() -> Vec<Value> {
    vec![
        json!({
            "name": "agent.disconnect",
            "title": "断开联机",
            "description": "在远端联机模式下主动优雅断开当前会话（通知服务端离场）。",
            "inputSchema": {"type": "object", "properties": {}},
            "readOnly": false,
        }),
        json!({
            "name": "agent.reconnect",
            "title": "重连联机",
            "description": "在远端联机模式下重新接入原服务端并重新同步世界、背包与玩家位置。",
            "inputSchema": {"type": "object", "properties": {}},
            "readOnly": false,
        }),
    ]
}

impl RemoteLink {
    pub(crate) fn after(
        &mut self,
        game: &mut VoxelGame,
        out: &FrameOutput,
        dt: f32,
    ) -> Result<(), String> {
        if let Some(at) = out.chest.or(out.furnace) {
            self.query_chest([at.x, at.y, at.z]);
        }
        if let Some(at) = out.opened {
            self.opening = Some(at);
            self.query_machine([at.x, at.y, at.z]);
        }
        if let Some((pos, data)) = self.chest.take() {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            if game.is_furnace_block(at) {
                game.install_remote_furnace(at, &data)?;
            } else {
                let (_, data) = LockWindow::window(&data)?;
                game.install_remote_chest(at, data)?;
            }
        }
        if let Some(at) = self.opening {
            let pos = [at.x, at.y, at.z];
            if let Some((_, data)) = self.machine.take_if(|(p, _)| *p == pos) {
                self.opening = None;
                match game.remote_quick(at, data.as_deref()) {
                    QuickReply::Done { cmds, .. } => {
                        for c in cmds {
                            self.factory(pos, c.kind, &c.item, c.count);
                        }
                    }
                    QuickReply::Open if data.is_none() => self.factory(pos, USE, "use", 1),
                    QuickReply::Open => {}
                    QuickReply::Container { .. } => {}
                }
            }
        }
        self.send(game, dt);
        self.lost.clone().map_or(Ok(()), Err)
    }

    pub(crate) fn attach_json(&self, v: &mut Value) {
        v["multiplayer"] = json!(true);
        v["clock_mode"] = json!("realtime");
        v["connection"] = json!({
            "state": self.state_name(),
            "addr": self.cfg.addr.to_string(),
            "reason": self.last_disconnect_reason,
        });
        v["roster"] = json!(self.roster);
        let peers: Vec<Value> = self
            .peers
            .iter()
            .map(|p| {
                json!({
                    "name": p.name,
                    "pos": p.pose.feet,
                    "yaw_deg": p.pose.yaw.to_degrees(),
                    "pitch_deg": p.pose.pitch.to_degrees(),
                    "crouching": p.pose.crouching,
                })
            })
            .collect();
        v["peers"] = json!(peers);
    }
}
