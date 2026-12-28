//! 背包同步查询（`MWK1`）：客户端按票据取回自己当前模式的服务端权威背包。
//!
//! 背包编码用 `mw-player-store` 的公开线上格式，物品以稳定物品键表示。本层只搬运字节，
//! 解码由持有物品表的客户端完成。回复固定为 `revision u64 · mode u8 · 长度 u32 · 背包字节`。

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{ensure, Context, Result};
use mw_mod_player::Mode;
use mw_player_store::{encode_inv, MAX_INV_BYTES};
use mw_session::PlayerId;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const INV_REQUEST: &[u8; 4] = b"MWK1";

/// 某玩家在某一玩家修订下的背包快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvSnapshot {
    /// 玩家私有状态的修订，与背包命令的 `expect_rev` 同一计数。
    pub revision: u64,
    /// 背包所属模式：`true` 为创造。
    pub creative: bool,
    /// [`mw_player_store::encode_inv`] 的输出。
    pub data: Vec<u8>,
    /// 历练与铭刻候选所需的数值。
    pub ench: EnchantProgress,
}

/// 客户端预览铭刻候选要用的数值：历练、推进序号和本人的玩家编号。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnchantProgress {
    /// 可消费的历练与推进序号。
    pub progress: mw_items::PlayerProgress,
    /// 本人的玩家编号，候选池按它分开。
    pub player: u64,
    /// 候选池种子，见 [`offer_seed`](super::command_enchant::offer_seed)；不是地形种子。
    pub seed: u64,
}

/// `EnchantProgress` 的线上长度：五个小端 `u64`。
const ENCH_LEN: usize = 40;

impl EnchantProgress {
    fn put(&self, out: &mut Vec<u8>) {
        let p = self.progress;
        for v in [
            p.xp,
            p.total_xp_earned,
            p.ench_nonce,
            self.player,
            self.seed,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    fn read(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() == ENCH_LEN, "invalid enchant progress length");
        let at = |i: usize| -> Result<u64> {
            Ok(u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into()?))
        };
        Ok(Self {
            progress: mw_items::PlayerProgress {
                xp: at(0)?,
                total_xp_earned: at(1)?,
                ench_nonce: at(2)?,
            },
            player: at(3)?,
            seed: at(4)?,
        })
    }
}

impl InvSnapshot {
    /// 编码为规范小端字节。
    pub fn encode(&self) -> Result<Vec<u8>> {
        ensure!(self.data.len() <= MAX_INV_BYTES, "inventory too large");
        let mut out = Vec::with_capacity(13 + self.data.len() + ENCH_LEN);
        out.extend_from_slice(&self.revision.to_le_bytes());
        out.push(u8::from(self.creative));
        out.extend_from_slice(&(self.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.data);
        self.ench.put(&mut out);
        Ok(out)
    }

    /// 解码并拒绝超长、截断和多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 13, "truncated inventory header");
        let revision = u64::from_le_bytes(bytes[0..8].try_into()?);
        let creative = match bytes[8] {
            0 => false,
            1 => true,
            _ => anyhow::bail!("invalid inventory mode"),
        };
        let len = u32::from_le_bytes(bytes[9..13].try_into()?) as usize;
        ensure!(len <= MAX_INV_BYTES, "inventory too large");
        ensure!(
            bytes.len() == 13 + len + ENCH_LEN,
            "invalid inventory length"
        );
        Ok(Self {
            revision,
            creative,
            data: bytes[13..13 + len].to_vec(),
            ench: EnchantProgress::read(&bytes[13 + len..])?,
        })
    }

    /// 从回复流读出一份快照。长度先于分配被限制。
    pub(crate) async fn read_from(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let mut header = [0u8; 13];
        reader.read_exact(&mut header).await?;
        let len = u32::from_le_bytes(header[9..13].try_into()?) as usize;
        ensure!(len <= MAX_INV_BYTES, "inventory too large");
        let mut bytes = Vec::with_capacity(13 + len + ENCH_LEN);
        bytes.extend_from_slice(&header);
        bytes.resize(13 + len + ENCH_LEN, 0);
        reader.read_exact(&mut bytes[13..]).await?;
        Self::decode(&bytes)
    }
}

/// 在模拟线程上读取玩家当前模式的背包。玩家不在场时没有快照。
pub(super) fn snapshot(st: &AuthorityState, player: PlayerId) -> Result<InvSnapshot> {
    let core = st
        .players
        .state
        .core(player.0)
        .context("player not present")?;
    let data = encode_inv(st.players.registry(), core.active())
        .map_err(|e| anyhow::anyhow!("encode inventory: {e}"))?;
    Ok(InvSnapshot {
        revision: st.players.state.rev(player.0),
        creative: core.mode == Mode::Creative,
        data,
        ench: EnchantProgress {
            progress: core.progress,
            player: player.0,
            seed: super::command_enchant::offer_seed(st.server.world_seed),
        },
    })
}

impl AuthorityService {
    pub(crate) async fn respond_inv(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::InvQuery { ticket, reply })?;
        rx.await.context("authority stopped")??.encode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_round_trips_and_rejects_bad_lengths() {
        let snap = InvSnapshot {
            revision: 9,
            creative: true,
            data: vec![1, 2, 3],
            ench: EnchantProgress {
                player: 7,
                seed: 11,
                ..Default::default()
            },
        };
        let bytes = snap.encode().unwrap();
        assert_eq!(InvSnapshot::decode(&bytes).unwrap(), snap);
        assert!(InvSnapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(InvSnapshot::decode(&extra).is_err());
        let mut bad_mode = bytes;
        bad_mode[8] = 2;
        assert!(InvSnapshot::decode(&bad_mode).is_err());
    }
}
