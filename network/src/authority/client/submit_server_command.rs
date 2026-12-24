//! 从 `client` 拆出：`submit_server_command`、`place_block`、`read_roster` 等。

use super::*;

pub(super) async fn read_roster(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
) -> Result<Vec<u8>> {
    let mut header = [0u8; 12];
    reader.read_exact(&mut header).await?;
    let count = u32::from_le_bytes(header[8..12].try_into()?) as usize;
    ensure!(count <= MAX_ROSTER_PLAYERS, "roster count too large");
    let mut body = vec![0u8; 12 + count * 8];
    body[..12].copy_from_slice(&header);
    reader.read_exact(&mut body[12..]).await?;
    for _ in 0..count {
        let len = reader.read_u8().await?;
        let start = body.len() + 1;
        body.push(len);
        body.resize(start + usize::from(len), 0);
        reader.read_exact(&mut body[start..]).await?;
    }
    Ok(body)
}

pub(super) async fn read_handshake(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
) -> Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_le_bytes(len_buf) as usize;
    ensure!(
        (1..=MAX_HANDSHAKE_LEN * 2).contains(&len),
        "handshake reply length out of bounds"
    );
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await?;
    Ok(body)
}

impl LiveClient {
    /// 使用显式 `OpId` 提交一条服务端斜杠命令（同 `OpId` 与命令行可跨传输幂等重试）。
    pub async fn submit_server_command(
        &self,
        mode: Mode,
        op: OpId,
        line: &str,
    ) -> Result<(Transport, ServerCommandReceipt)> {
        ensure!(op.0 > 0, "invalid operation id");
        let body = line.as_bytes();
        ensure!(
            !body.is_empty() && body.len() <= MAX_SERVER_CMD_LEN,
            "command length out of range"
        );
        let mut req = Vec::with_capacity(SERVER_CMD_REQUEST.len() + 32 + 8 + 4 + body.len());
        req.extend_from_slice(SERVER_CMD_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&op.0.to_le_bytes());
        req.extend_from_slice(&(body.len() as u32).to_le_bytes());
        req.extend_from_slice(body);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let data = timeout(REQUEST_DEADLINE, async {
            let mut out = Vec::new();
            reply.read_to_end(&mut out).await?;
            Ok::<_, anyhow::Error>(out)
        })
        .await
        .context("server command timed out")??;
        Ok((transport, ServerCommandReceipt::decode(&data)?))
    }

    /// 通过内置 `Outbox` 分配新 `OpId` 并提交放置方块命令，成功后自动确认回执。
    pub async fn place_block(
        &mut self,
        mode: Mode,
        pos: [Coord; 3],
        block: impl Into<String>,
    ) -> Result<(Transport, OpId, CommandReceipt)> {
        let cmd = AuthorityCommand::PlaceBlock {
            pos,
            block: block.into(),
        };
        let encoded = cmd.encode()?;
        let (op, _) = self
            .outbox
            .submit(encoded)
            .map_err(|e| anyhow!("outbox rejected {e:?}"))?;
        let result = self.submit_command(mode, op, &cmd).await;
        if let Err(err) = &result {
            // 退役的命令只能核对权威状态，不再留在可重试队列中。
            if matches!(
                RequestError::of(err),
                Some(RequestError::ResyncRequired | RequestError::StaleDimension)
            ) {
                self.outbox.on_result(op);
            }
        }
        let (transport, receipt) = result?;
        self.outbox.on_result(op);
        Ok((transport, op, receipt))
    }
}
