//! 实时权威服务端在线玩家列表查询（`MWL1`）的规范编码与解码。

use super::state::AuthorityState;
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;

pub(crate) const ROSTER_REQUEST: &[u8; 4] = b"MWL1";

/// 单次在线玩家列表响应允许包含的最大玩家数量。
pub const MAX_ROSTER_PLAYERS: usize = 4096;

/// 服务端返回的当前在线玩家与发布修订号快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RosterSnapshot {
    /// 服务端当前发布修订号。场景发布和吸物箱收到物品都会推进此值。
    pub revision: u64,
    /// 当前活跃的授权玩家编号（按编号升序去重）。
    pub players: Vec<PlayerId>,
    /// 和 `players` 一一对应的登记名字，没有名字的是空串；给指令补全用。
    pub names: Vec<String>,
}

impl RosterSnapshot {
    /// 编码为规范小端字节序列：`revision(u64) + count(u32) + count * player_id(u64)`，
    /// 之后按同样顺序是 `count` 个 `u8` 长度加名字。
    pub fn encode(&self) -> Result<Vec<u8>> {
        ensure!(
            self.players.len() <= MAX_ROSTER_PLAYERS,
            "roster too large: {}",
            self.players.len()
        );
        let mut out = Vec::with_capacity(12 + self.players.len() * 8);
        out.extend_from_slice(&self.revision.to_le_bytes());
        out.extend_from_slice(&(self.players.len() as u32).to_le_bytes());
        for player in &self.players {
            out.extend_from_slice(&player.0.to_le_bytes());
        }
        ensure!(self.names.len() == self.players.len(), "roster names");
        for name in &self.names {
            out.push(u8::try_from(name.len()).context("roster name too long")?);
            out.extend_from_slice(name.as_bytes());
        }
        Ok(out)
    }

    /// 从规范小端字节序列解码在线玩家列表快照。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 12, "truncated roster header");
        let revision = u64::from_le_bytes(bytes[0..8].try_into()?);
        let count = u32::from_le_bytes(bytes[8..12].try_into()?) as usize;
        ensure!(count <= MAX_ROSTER_PLAYERS, "roster count too large");
        let expected = 12usize
            .checked_add(count.checked_mul(8).context("roster length overflow")?)
            .context("roster length overflow")?;
        ensure!(bytes.len() >= expected, "invalid roster length");
        let mut players = Vec::with_capacity(count);
        for i in 0..count {
            let offset = 12 + i * 8;
            let id = u64::from_le_bytes(bytes[offset..offset + 8].try_into()?);
            players.push(PlayerId(id));
        }
        let mut rest = &bytes[expected..];
        let mut names = Vec::with_capacity(count);
        for _ in 0..count {
            let (&len, tail) = rest.split_first().context("truncated roster name")?;
            let (name, tail) = tail
                .split_at_checked(usize::from(len))
                .context("truncated roster name")?;
            names.push(std::str::from_utf8(name)?.to_owned());
            rest = tail;
        }
        ensure!(rest.is_empty(), "invalid roster length");
        Ok(Self {
            revision,
            players,
            names,
        })
    }
}

/// 多久没有动静就不再列出。
const ROSTER_TTL_MS: u64 = 15_000;

/// 当前在线名单。
pub(super) fn roster_snapshot(st: &mut AuthorityState) -> RosterSnapshot {
    let now = st.server.started.elapsed().as_millis() as u64;
    st.online
        .active_players
        .retain(|_, last| now.saturating_sub(*last) <= ROSTER_TTL_MS);
    let players: Vec<PlayerId> = st
        .online
        .active_players
        .keys()
        .copied()
        .take(MAX_ROSTER_PLAYERS)
        .collect();
    let names = players
        .iter()
        .map(|&id| st.grants.display_name(id).unwrap_or_default())
        .collect();
    RosterSnapshot {
        revision: st.online.next_scene_rev.saturating_sub(1),
        players,
        names,
    }
}
