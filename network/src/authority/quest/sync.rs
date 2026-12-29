//! 任务书同步（`MWQK`）：界面取状态、发操作走同一个请求。
//!
//! 请求体：`[b"MWQK"][ticket 32][u64 手里的书版本][u32 命令长度][命令 JSON，可为空]`。
//! 回复体：`[u32 LE 长度][Snapshot JSON]`。书版本对不上时快照里带整本书。

use crate::authority::client::LiveClient;
use crate::authority::service::AuthorityService;
use crate::authority::state::{AuthorityState, SimRequest};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{ensure, Context, Result};
use mw_packs::quests::{Command, Snapshot};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;
use tokio::time::timeout;

/// 任务书请求标记。
pub(crate) const QUEST_REQUEST: &[u8; 4] = b"MWQK";
/// 快照字节上限，按几千个任务的整本书留余量。
pub const MAX_QUEST_BYTES: usize = 16 * 1024 * 1024;
/// 命令字节上限。
const MAX_COMMAND_BYTES: usize = 64 * 1024;

impl AuthorityService {
    pub(crate) async fn respond_quest(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.check_player_access(&ticket)?;
        let have = reader.read_u64_le().await?;
        let len = reader.read_u32_le().await? as usize;
        ensure!(len <= MAX_COMMAND_BYTES, "quest command too large");
        let mut body = vec![0; len];
        reader.read_exact(&mut body).await?;
        let command = (len > 0)
            .then(|| serde_json::from_slice::<Command>(&body).context("decode quest command"))
            .transpose()?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Quest {
            ticket,
            have,
            command,
            reply,
        })?;
        let snapshot = rx.await.context("authority stopped")??;
        let json = serde_json::to_vec(&snapshot)?;
        ensure!(json.len() <= MAX_QUEST_BYTES, "quest snapshot too large");
        let mut out = (json.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&json);
        Ok(out)
    }
}

impl AuthorityService {
    /// 进程内宿主读 `ticket` 名下的任务书快照，不经网络。模拟线程处理到时回话，
    /// 暂停或手动推进的宿主要先走一拍。
    pub fn quest_snapshot(&self, ticket: [u8; 32]) -> Result<oneshot::Receiver<Result<Snapshot>>> {
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Quest {
            ticket,
            have: 0,
            command: None,
            reply,
        })?;
        Ok(rx)
    }
}

/// 在模拟线程上鉴权、执行操作并取快照。
pub(in crate::authority) fn answer(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    have: u64,
    command: Option<Command>,
) -> Result<Snapshot> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("quest access denied")?;
    let now = st.server.started.elapsed().as_millis() as u64;
    st.online.active_players.insert(player, now);
    st.ensure_player(player, ticket, now)?;
    if let Some(command) = command {
        super::command::run(st, player, &command)?;
    }
    let team = super::team_key(st, player);
    let can_edit = super::can_edit(st, player);
    let (advancements, stats) = super::advancements::snapshot(st, player);
    let host = &st.story.quest;
    Ok(Snapshot {
        revision: host.revision,
        player: player.0,
        book: (have != host.revision).then(|| host.book.to_layer()),
        progress: host.ledger.team(team),
        can_edit,
        advancements: Some(advancements),
        stats: Some(stats),
    })
}

impl LiveClient {
    /// 取任务书状态，可顺带执行一个操作。`have` 是手里那本书的版本，没有填零。
    pub async fn quest_sync(
        &self,
        mode: Mode,
        have: u64,
        command: Option<&Command>,
    ) -> Result<(Transport, Snapshot)> {
        let body = command.map(serde_json::to_vec).transpose()?;
        let body = body.unwrap_or_default();
        let mut req = QUEST_REQUEST.to_vec();
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&have.to_le_bytes());
        req.extend_from_slice(&(body.len() as u32).to_le_bytes());
        req.extend_from_slice(&body);
        let (transport, reply) = self.session.request(mode, &req).await?;
        let data = timeout(REQUEST_DEADLINE, async {
            let mut buf = Vec::new();
            reply
                .take((MAX_QUEST_BYTES + 4) as u64)
                .read_to_end(&mut buf)
                .await?;
            Ok::<_, anyhow::Error>(buf)
        })
        .await
        .context("quest request timed out")??;
        ensure!(data.len() >= 4, "truncated quest reply");
        let len = u32::from_le_bytes(data[..4].try_into()?) as usize;
        ensure!(data.len() == 4 + len, "truncated quest snapshot");
        let snapshot = serde_json::from_slice(&data[4..]).context("decode quest snapshot")?;
        Ok((transport, snapshot))
    }
}
