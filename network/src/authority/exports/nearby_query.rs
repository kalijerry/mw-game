//! 附近可用箱子合成库存查询（`MWB2`）：由服务端按触达范围与锁权限汇总，客户端只读展示。
//!
//! 请求体：`[b"MWB2" (4 字节)][ticket (32 字节)]`。
//! 回复体：`[count: u32 LE]` + `count × [key_len: u16 LE][key_utf8][amount: u32 LE]`（按键升序）。

use crate::authority::client::LiveClient;
use crate::authority::service::AuthorityService;
use crate::authority::state::{AuthorityState, SimRequest};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{ensure, Context, Result};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;
use tokio::time::timeout;

/// 附近可用箱子合成库存查询标记（`MWB2`）。
pub(crate) const NEARBY_REQUEST: &[u8; 4] = b"MWB2";

/// 单次回复允许的最大物品种类数。
pub const MAX_NEARBY_ENTRIES: usize = 512;

/// 单条物品键的最大 UTF-8 字节数。
const MAX_KEY_BYTES: usize = 128;

/// 单次回复的最大总字节数，防异常载荷过度分配。
const MAX_NEARBY_BYTES: usize = 4 + MAX_NEARBY_ENTRIES * (2 + MAX_KEY_BYTES + 4);

/// 将 `(item_key, count)` 汇总编码为规范小端字节。
pub(in crate::authority) fn encode_reply(entries: &[(String, u32)]) -> Result<Vec<u8>> {
    ensure!(
        entries.len() <= MAX_NEARBY_ENTRIES,
        "too many nearby stock entries"
    );
    let mut out = Vec::with_capacity(4 + entries.len() * 16);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (key, count) in entries {
        let bytes = key.as_bytes();
        ensure!(
            !bytes.is_empty() && bytes.len() <= MAX_KEY_BYTES,
            "invalid nearby stock item key length"
        );
        out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(bytes);
        out.extend_from_slice(&count.to_le_bytes());
    }
    ensure!(
        out.len() <= MAX_NEARBY_BYTES,
        "nearby stock reply too large"
    );
    Ok(out)
}

/// 解码 `MWB2` 回复帧，拒绝截断、越界、空键、非法 UTF-8 与尾部多余字节。
pub(in crate::authority) fn decode_reply(bytes: &[u8]) -> Result<Vec<(String, u32)>> {
    ensure!(bytes.len() >= 4, "truncated nearby stock reply");
    ensure!(
        bytes.len() <= MAX_NEARBY_BYTES,
        "nearby stock reply too large"
    );
    let count = u32::from_le_bytes(bytes[0..4].try_into()?) as usize;
    ensure!(count <= MAX_NEARBY_ENTRIES, "too many nearby stock entries");
    let mut cur = &bytes[4..];
    let mut out = Vec::with_capacity(count.min(64));
    for _ in 0..count {
        ensure!(cur.len() >= 6, "truncated nearby stock entry");
        let len = u16::from_le_bytes(cur[0..2].try_into()?) as usize;
        ensure!(
            len > 0 && len <= MAX_KEY_BYTES && cur.len() >= 2 + len + 4,
            "bad nearby stock item key length"
        );
        let key = std::str::from_utf8(&cur[2..2 + len])
            .context("invalid nearby stock item key utf8")?
            .to_owned();
        let amount = u32::from_le_bytes(cur[2 + len..6 + len].try_into()?);
        out.push((key, amount));
        cur = &cur[6 + len..];
    }
    ensure!(cur.is_empty(), "trailing bytes in nearby stock reply");
    Ok(out)
}

/// 在模拟线程上鉴权并汇总玩家触达范围内可用箱子的可取数量。
pub(in crate::authority) fn answer(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
) -> Result<Vec<(String, u32)>> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("nearby stock access denied")?;
    let now = st.server.started.elapsed().as_millis() as u64;
    st.online.active_players.insert(player, now);
    st.ensure_player(player, ticket, now)?;
    Ok(super::super::exec_craft::nearby_stock(st, player))
}

impl AuthorityService {
    /// 处理 `MWB2` 附近可用箱子库存查询请求。
    pub(crate) async fn respond_nearby(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::NearbyStockQuery { ticket, reply })?;
        let entries = rx.await.context("authority stopped")??;
        encode_reply(&entries)
    }
}

impl LiveClient {
    /// 拉取服务端按触达范围与锁权限汇总的附近可用箱子库存。
    pub async fn fetch_nearby_stock(&self, mode: Mode) -> Result<(Transport, Vec<(String, u32)>)> {
        let mut req = Vec::with_capacity(NEARBY_REQUEST.len() + 32);
        req.extend_from_slice(NEARBY_REQUEST);
        req.extend_from_slice(&self.ticket);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let count = timeout(REQUEST_DEADLINE, reply.read_u32_le())
            .await
            .context("nearby stock request timed out")?? as usize;
        ensure!(count <= MAX_NEARBY_ENTRIES, "too many nearby stock entries");
        let mut body = Vec::with_capacity(4 + count.min(64) * 16);
        body.extend_from_slice(&(count as u32).to_le_bytes());
        for _ in 0..count {
            let len = timeout(REQUEST_DEADLINE, reply.read_u16_le())
                .await
                .context("nearby stock request timed out")?? as usize;
            ensure!(
                len > 0 && len <= MAX_KEY_BYTES,
                "bad nearby stock item key length"
            );
            let mut entry = vec![0u8; len + 4];
            timeout(REQUEST_DEADLINE, reply.read_exact(&mut entry))
                .await
                .context("nearby stock request timed out")??;
            body.extend_from_slice(&(len as u16).to_le_bytes());
            body.extend_from_slice(&entry);
        }
        let mut extra = [0u8; 1];
        let tail = timeout(REQUEST_DEADLINE, reply.read(&mut extra))
            .await
            .context("nearby stock request timed out")??;
        ensure!(tail == 0, "trailing bytes in nearby stock reply");
        Ok((transport, decode_reply(&body)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearby_reply_round_trips_and_rejects_malformed_bytes() {
        let sample = vec![("iron_ingot".to_owned(), 12), ("plank".to_owned(), 4)];
        let encoded = encode_reply(&sample).unwrap();
        assert_eq!(decode_reply(&encoded).unwrap(), sample);
        assert_eq!(decode_reply(&encode_reply(&[]).unwrap()).unwrap(), vec![]);
        assert!(decode_reply(&encoded[..encoded.len() - 1]).is_err());
        let mut extra = encoded;
        extra.push(0);
        assert!(decode_reply(&extra).is_err());
        assert!(encode_reply(&vec![("a".to_owned(), 1); MAX_NEARBY_ENTRIES + 1]).is_err());
        assert!(encode_reply(&[(String::new(), 1)]).is_err());
        assert!(encode_reply(&[("k".repeat(MAX_KEY_BYTES + 1), 1)]).is_err());
        let mut bad_utf8 = Vec::new();
        bad_utf8.extend_from_slice(&1u32.to_le_bytes());
        bad_utf8.extend_from_slice(&2u16.to_le_bytes());
        bad_utf8.extend_from_slice(&[0xff, 0xfe]);
        bad_utf8.extend_from_slice(&1u32.to_le_bytes());
        assert!(decode_reply(&bad_utf8).is_err());
    }
}
