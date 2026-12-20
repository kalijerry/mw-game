//! 每条命令由服务端重新检查独立许可。普通聊天不授予任何修改权限。
use super::{AuthorityState, ChatStatus, PlayerId, TicketDigest};
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use mw_world::BlockPos;

pub(super) fn execute(
    st: &mut AuthorityState,
    id: PlayerId,
    ticket: &TicketDigest,
    text: &str,
) -> ChatStatus {
    let words: Vec<_> = text.split_ascii_whitespace().collect();
    let Some((&name, args)) = words.split_first() else {
        return ChatStatus::Invalid;
    };
    if name == "me" && !args.is_empty() {
        return st.chat.broadcast(id, format!("* {}", args.join(" ")));
    }
    if !st.grants.permits_command(id, name) {
        return ChatStatus::Denied;
    }
    match (name, args) {
        ("setblock", [x, y, z, block]) => {
            let Some([x, y, z]) = coords([x, y, z], st.player_position(id)) else {
                return ChatStatus::Invalid;
            };
            let pos = BlockPos::new(x.floor() as i32, y.floor() as i32, z.floor() as i32);
            if st.grants.can_edit(ticket, pos.chunk()).is_none() {
                return ChatStatus::Denied;
            }
            if !st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .is_some_and(|(_, s)| s.chunks.contains_key(&pos.chunk()))
            {
                return ChatStatus::Unavailable;
            }
            let Some(revision) = st.world.revision(TERRAIN_ID) else {
                return ChatStatus::Unavailable;
            };
            let Some(op) = revision.checked_add(1) else {
                return ChatStatus::Unavailable;
            };
            let block = if block.contains(':') {
                block.to_string()
            } else {
                format!("base:{block}")
            };
            // 玩家零号保留给服务端，命令幂等号与普通玩家放置账本相互隔离。
            let cmd = mw_runtime::RawCmd {
                player: 0,
                op,
                expected_revision: revision,
                target: TERRAIN_ID.into(),
                payload: format!("place {} {} {} {block}", pos.x, pos.y, pos.z).into_bytes(),
            };
            if st.world.submit(cmd).is_err() {
                return ChatStatus::Invalid;
            }
            st.mark_chunk_dirty(pos.chunk());
            ChatStatus::Ok
        }
        // 只有背包分片与世界能同时提交后才能安全地发放物品。
        ("give", _) => ChatStatus::Unavailable,
        ("time" | "weather" | "tp", _) => other(st, id, ticket, name, args),
        _ => ChatStatus::Invalid,
    }
}

fn coords(words: [&str; 3], base: Option<[f32; 3]>) -> Option<[f32; 3]> {
    let mut out = [0.; 3];
    for (i, word) in words.into_iter().enumerate() {
        let v = if let Some(delta) = word.strip_prefix('~') {
            base?[i]
                + if delta.is_empty() {
                    0.
                } else {
                    delta.parse::<f32>().ok()?
                }
        } else {
            word.parse::<f32>().ok()?
        };
        if !v.is_finite() || v.abs() > 2_000_000. {
            return None;
        }
        out[i] = v;
    }
    Some(out)
}

fn other(
    st: &mut AuthorityState,
    id: PlayerId,
    ticket: &TicketDigest,
    name: &str,
    args: &[&str],
) -> ChatStatus {
    if name == "tp" {
        let dest = match args {
            [x, y, z] => coords([x, y, z], st.player_position(id)),
            ["spawn"] => crate::authority::spawn::find_spawn(st, ticket)
                .ok()
                .map(|p| [p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5]),
            _ => None,
        };
        let Some(feet) = dest else {
            return ChatStatus::Invalid;
        };
        if !st.teleport_player(id, ticket, feet) {
            return ChatStatus::Denied;
        }
        return ChatStatus::Teleport(feet);
    }
    st.wildlife.adjust(name, args)
}
