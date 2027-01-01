//! 从 `recovery` 拆出：`read_authority`、`fetch_spawn`、`query_command` 等。

use super::*;

impl LiveClient {
    pub(super) async fn read_authority(&self, mode: Mode, req: &[u8]) -> Result<Vec<u8>> {
        let (_, reply) = self.session.request(mode, req).await?;
        let mut buf = Vec::new();
        let extra = if req.starts_with(SPAWN_REQUEST) {
            mw_worldgen::landscape::MAX_FILE_BYTES as u64 + 12
        } else {
            0
        };
        timeout(
            REQUEST_DEADLINE,
            reply
                .take(160 + MAX_SCOPE_BYTES as u64 + extra)
                .read_to_end(&mut buf),
        )
        .await
        .map_err(|_| RequestError::Timeout)??;
        Ok(buf)
    }

    /// 读取当前开服实例中这个玩家的安全出生位置和操作号上界。
    pub async fn fetch_spawn(&self, mode: Mode) -> Result<Spawn> {
        let req = [SPAWN_REQUEST.as_slice(), &self.ticket].concat();
        let data = self.read_authority(mode, &req).await?;
        ensure!(data.len() > 66, "invalid spawn length");
        let (land, rest) = FarLand::decode(&data[66..])?;
        let (map_rules, rest) = MapRules::decode(rest)?;
        let (scope, tail) = DimScope::decode_prefix(rest)?;
        let view: [u8; 2] = data[64..66].try_into()?;
        let (sim_distance, vel) = spawn::decode_spawn_tail(tail, view[0])?;
        let mut feet = [0.; 3];
        for (v, raw) in feet.iter_mut().zip(data.chunks_exact(8)) {
            *v = f64::from_le_bytes(raw.try_into()?);
        }
        let inside = feet[1].abs() < 8_000_000. && in_horizontal_bounds_f64(feet[0], feet[2]);
        ensure!(inside, "invalid spawn");
        self.set_scope(scope.clone());
        Ok(Spawn {
            scope,
            feet,
            commands: OpId(u64::from_le_bytes(data[24..32].try_into()?)),
            server_commands: OpId(u64::from_le_bytes(data[32..40].try_into()?)),
            scenes: OpId(u64::from_le_bytes(data[40..48].try_into()?)),
            instance: data[48..64].try_into()?,
            view,
            land,
            map_rules,
            sim_distance,
            vel,
        })
    }

    /// 只核账，不重发写请求。响应必须回显原号、摘要及有效结论。
    pub async fn query_command(
        &self,
        mode: Mode,
        op: OpId,
        cmd: &AuthorityCommand,
    ) -> Result<CommandOutcome> {
        self.query_command_in(mode, op, &self.scope(), cmd).await
    }

    /// 以命令最初提交时的作用域核对结果。玩家切维之后用它查迟到或丢失的回执。
    pub async fn query_command_in(
        &self,
        mode: Mode,
        op: OpId,
        scope: &DimScope,
        cmd: &AuthorityCommand,
    ) -> Result<CommandOutcome> {
        let raw = cmd.encode()?;
        let mut req = [QUERY_REQUEST.as_slice(), &self.ticket].concat();
        req.extend(op.0.to_le_bytes());
        scope.encode_into(&mut req);
        req.extend((raw.len() as u32).to_le_bytes());
        req.extend(&raw);
        let data = self.read_authority(mode, &req).await?;
        ensure!(
            data.len() >= 17
                && data[..8] == op.0.to_le_bytes()
                && data[8..16] == mw_session::digest(&raw).0.to_le_bytes(),
            "receipt mismatch"
        );
        match &data[16..] {
            [0] => Ok(CommandOutcome::Unknown),
            [1, why @ ..] => Ok(CommandOutcome::NotExecuted(Refusal::decode(why))),
            [2, raw @ ..] => {
                let receipt = CommandReceipt::decode(raw)?;
                ensure!(
                    cmd.receipt_target_ok(receipt.chunk),
                    "receipt target mismatch"
                );
                Ok(CommandOutcome::Applied(receipt))
            }
            _ => anyhow::bail!("invalid command outcome"),
        }
    }
}
