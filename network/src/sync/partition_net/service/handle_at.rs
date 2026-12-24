//! 从 `service` 拆出：`handle_at`、`reply_at`、`table_update`。

use super::*;

impl PartitionService {
    /// 同 [`PartitionService::handle`]，时钟由调用方给出（毫秒），测试用它推进时间。
    pub fn handle_at(&self, ticket: &[u8; 32], body: &[u8], now: u64) -> Result<Vec<u8>> {
        let (player, _) = (self.authorize)(ticket).context("actor access denied")?;
        self.reply_at(
            player,
            body,
            now,
            |st, item| st.subs.authorize(player, item.chunk, item.sub_epoch),
            None,
        )
    }

    /// `revoked` 为空时，`NoAccess` 的撤销代次上界取自本服务的订阅表；宿主自行维护
    /// 订阅代次时由它给出上界，否则客户端无法据此清理已失效的状态。
    pub(in super::super) fn reply_at(
        &self,
        player: PlayerId,
        body: &[u8],
        now: u64,
        authorize: impl Fn(&State, &Item) -> Access,
        revoked: Option<&dyn Fn(&Item) -> u64>,
    ) -> Result<Vec<u8>> {
        let (have_table, items) = decode_request(body, self.cfg.max_chunks)?;
        let have = have_table as usize;
        // 客户端的表比服务端长，说明两边不是同一份世界，无法继续。
        ensure!(have <= self.names.len(), RequestError::Rejected);
        let table = self.table_update(have);
        let mut out = Vec::new();
        let mut st = self.lock();
        // 请求可能逆序到达。序号与订阅检查、区块读数在同一临界区内确定。
        st.server_seq = st
            .server_seq
            .checked_add(1)
            .context("actor reply sequence exhausted")?;
        encode_head(
            &mut out,
            st.server_seq,
            self.names.len() as u32,
            &table,
            items.len(),
        );
        debug_assert_eq!(out.len(), table_bytes(&table) + REPLY_HEAD);
        if now.saturating_sub(st.swept_at) >= SWEEP_EVERY_MS {
            st.swept_at = now;
            st.store.expire(now);
        }
        for (i, item) in items.iter().enumerate() {
            // 即使余下区块全部撤权，仍要能逐项给出代次。
            let later = (items.len() - i - 1) * RECORD_RESERVE;
            let room = MAX_REPLY_BYTES.saturating_sub(out.len() + later);
            let access = authorize(&st, item);
            let mut reply = self.one(&mut st, player, item, access, room, now);
            if let (Some(revoked), Some(Payload::Revoked { through })) =
                (revoked, reply.payload.as_mut())
            {
                *through = revoked(item);
            }
            let before = out.len();
            encode_chunk(&mut out, &reply);
            st.stats.record(item, &reply);
            debug_assert_eq!(out.len() - before, super::super::codec::chunk_bytes(&reply));
            ensure!(
                out.len() + later <= MAX_REPLY_BYTES,
                "actor reply exceeds budget"
            );
        }
        Ok(out)
    }

    /// 客户端缺的名称，限制在一次回复的名称表字节预算内；剩下的下次再发。
    pub(super) fn table_update(&self, have: usize) -> TableUpdate {
        let mut bytes = 6;
        let mut names = Vec::new();
        for n in &self.names[have..] {
            if bytes + 2 + n.len() > MAX_TABLE_BYTES {
                break;
            }
            bytes += 2 + n.len();
            names.push(n.clone());
        }
        TableUpdate {
            base_len: have as u32,
            names,
        }
    }
}
