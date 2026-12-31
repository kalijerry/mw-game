//! 客户端向服务端要生物、环境、村庄和击杀记录。
use super::{super::LiveClient, wire::LIMIT, WildlifeClient, REQUEST};
use crate::{
    dimension::DimScope,
    limits::REQUEST_DEADLINE,
    sync::{part_encode_scoped_request, MAX_REPLY_BYTES},
    Mode, Session,
};
use anyhow::{ensure, Context, Result};
use mw_wire::MAX_FRAME;
use mw_world::ChunkPos;
use tokio::{io::AsyncReadExt, task::JoinSet, time::timeout};

impl LiveClient {
    /// 取本人眼里的村庄状态（[`mw_village::VillageState`] 的编码）。
    pub async fn fetch_village(&self, mode: Mode) -> Result<Vec<u8>> {
        let mut req = REQUEST.to_vec();
        req.extend(self.ticket);
        req.push(b'V');
        self.wildlife_reply(mode, &req, MAX_FRAME).await
    }

    /// 取本人可见区块内的近期击杀 `(seq, actor_id)`，用于客户端区分死亡与卸载。
    pub async fn fetch_deaths(&self, mode: Mode) -> Result<Vec<(u64, u64)>> {
        let mut req = REQUEST.to_vec();
        req.extend(self.ticket);
        req.push(b'D');
        let bytes = self.wildlife_reply(mode, &req, MAX_FRAME).await?;
        super::deaths::decode_deaths(&bytes)
    }

    /// 取本人可见区块内的纯底座生态生物元数据（幼体、停长、剪毛/毛色、命名牌与拴绳）。
    pub async fn fetch_ecology(&self, mode: Mode) -> Result<Vec<super::EcoActorMeta>> {
        let mut req = REQUEST.to_vec();
        req.extend(self.ticket);
        req.push(b'E');
        let bytes = self.wildlife_reply(mode, &req, MAX_REPLY_BYTES).await?;
        super::ecology::wire::decode_ecology(&bytes)
    }

    /// 拉取这些授权区块的 MWA3 生物增量（带当前维度作用域），同时取全局的 MWE1 环境、受伤序号和倒地状态。
    /// 区块每 64 个一批，各批一起发出去，慢线路上一轮只等一个来回；有生物走到别的区块去了就
    /// 再补问一次。返回被拒绝的区块。空视野也会同步环境。
    pub async fn fetch_wildlife(
        &self,
        mode: Mode,
        client: &mut WildlifeClient,
        positions: &[ChunkPos],
    ) -> Result<Vec<ChunkPos>> {
        let (env, hurt, down) = (self.tagged(b""), self.tagged(b"H"), self.tagged(b"K"));
        let mut denied = Vec::new();
        let (parts, env, hurt, down) = tokio::join!(
            self.fetch_parts(mode, client, positions, &mut denied),
            self.wildlife_reply(mode, &env, MAX_FRAME),
            self.wildlife_reply(mode, &hurt, MAX_REPLY_BYTES),
            self.wildlife_reply(mode, &down, MAX_REPLY_BYTES),
        );
        let scope = parts?;
        client.apply_environment(&env?)?;
        let near = client.take_astray();
        if !near.is_empty() {
            self.fetch_parts(mode, client, &near, &mut denied).await?;
        }
        self.ensure_current(&scope)?;
        client.apply_hurt_seqs(&hurt?)?;
        client.apply_down_actors(&down?)?;
        Ok(denied)
    }

    async fn fetch_parts(
        &self,
        mode: Mode,
        client: &mut WildlifeClient,
        positions: &[ChunkPos],
        denied: &mut Vec<ChunkPos>,
    ) -> Result<DimScope> {
        let scope = self.scope();
        let mut asked = Vec::new();
        for batch in positions
            .chunks(LIMIT)
            .chain(positions.is_empty().then_some(&[][..]))
        {
            asked.push(client.query(batch)?);
        }
        let mut replies = JoinSet::new();
        for (i, req) in asked.iter().enumerate() {
            let raw = part_encode_scoped_request(&self.ticket, &scope, req.have_table, &req.items);
            let session = self.session();
            replies.spawn(async move { (i, reply(&session, mode, &raw, MAX_REPLY_BYTES).await) });
        }
        while let Some(done) = replies.join_next().await {
            let (i, bytes) = done?;
            let bytes = bytes?;
            // 迟到的旧维度生物不得进入新维度的镜像：在应用之前核对作用域。
            self.ensure_current(&scope)?;
            denied.extend(client.apply(&asked[i], &bytes)?);
        }
        Ok(scope)
    }

    fn tagged(&self, tag: &[u8]) -> Vec<u8> {
        [&REQUEST[..], &self.ticket, tag].concat()
    }

    async fn wildlife_reply(&self, mode: Mode, query: &[u8], limit: usize) -> Result<Vec<u8>> {
        reply(&self.session, mode, query, limit).await
    }
}

async fn reply(session: &Session, mode: Mode, query: &[u8], limit: usize) -> Result<Vec<u8>> {
    let (_, stream) = session.request(mode, query).await?;
    let mut bytes = Vec::new();
    timeout(
        REQUEST_DEADLINE,
        stream.take(limit as u64 + 1).read_to_end(&mut bytes),
    )
    .await
    .context("wildlife request timed out")??;
    ensure!(bytes.len() <= limit, "oversized wildlife reply");
    Ok(bytes)
}
