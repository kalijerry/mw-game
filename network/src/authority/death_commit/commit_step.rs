//! 从 `death_commit` 拆出：`commit_step`、`shield_absorb`、`hurt` 等。

use super::*;

impl AuthorityState {
    pub(super) fn commit_step(
        &mut self,
        step: Step,
        who: (PlayerId, OpId, u64, Digest),
        ledger: Ledger,
        receipt: &[u8],
    ) -> Result<()> {
        let (player, op, now, _) = who;
        let world_write = if !step.terrain.is_empty() {
            let lines = step
                .terrain
                .iter()
                .map(|(p, b)| {
                    let name = self
                        .catalog
                        .block_names
                        .get(b.0 as usize)
                        .context("block name")?;
                    Ok(format!("place {} {} {} {name}", p[0], p[1], p[2]))
                })
                .collect::<Result<Vec<_>>>()?;
            let rev = self.world.revision(TERRAIN_ID).context("terrain missing")?;
            Some((TERRAIN_ID, (0, rev + 1), lines.join("\n").into_bytes()))
        } else if let Some(cmd) = step.drops {
            let rev = self.world.revision(DROPS_ID).context("drops missing")?;
            Some((DROPS_ID, (DEATH_WRITER, rev + 1), cmd))
        } else {
            None
        };
        let mut parts = Vec::new();
        parts.extend(self.player_part(player, &step.player));
        if let Some((stage, notice)) = &step.vitals {
            parts.push(self.life.vitals.part(player.0, stage, *notice));
        }
        parts.extend(
            step.diet
                .iter()
                .filter_map(|d| self.life.diets.part(player.0, d)),
        );
        if let Some((target, writer, payload)) = &world_write {
            parts.push(self.world_part(target, *writer, payload));
        }
        parts.extend(self.chest_part(&step.containers));
        let logged = self.log_parts(ledger, who, step.handoff, parts, receipt)?;
        if let Some((target, writer, payload)) = world_write {
            let expected_revision = self.world.revision(target).unwrap_or(0);
            let sent = self.world.submit(RawCmd {
                target: target.into(),
                player: writer.0,
                op: writer.1,
                expected_revision,
                payload,
            });
            if let Err(e) = sent {
                self.void_logged(logged, player, op, now);
                bail!("submit failed: {e:?}");
            }
        }
        let at = self.world.now_ms();
        self.players.commit_stage(step.player, at);
        self.chests.commit(step.containers, at);
        if let Some((stage, notice)) = step.vitals {
            self.life.vitals.commit(player.0, stage, notice, at);
        }
        if let Some(stage) = step.diet {
            self.life.diets.commit(stage, at);
        }
        let touched: std::collections::BTreeSet<ChunkPos> = step
            .terrain
            .iter()
            .map(|(p, _)| super::super::command::chunk_of_block(p))
            .collect();
        for pos in touched {
            self.mark_chunk_dirty(pos);
        }
        Ok(())
    }

    /// 戴着谐盾护符时先由护盾吸收；吸收后的点数才记进日志。
    pub(super) fn shield_absorb(
        &mut self,
        player: PlayerId,
        amount: u32,
        cause: DamageSource,
    ) -> u32 {
        let now = self.world.now_ms();
        let worn = self
            .players
            .state
            .core(player.0)
            .is_some_and(|core| core.active().loadout(self.players.registry()).shielded());
        if !worn || matches!(cause, DamageSource::Command | DamageSource::Void) {
            if !worn {
                self.life.vitals.shields.remove(&player.0);
            }
            return amount;
        }
        self.life
            .vitals
            .shields
            .entry(player.0)
            .or_default()
            .absorb(now, amount)
    }

    /// 服务端内部伤害入口，供敌怪命中（`mob_hits`）、爆炸与坠落调用：核对、推演并提交，死亡时一并办完遗物。
    ///
    /// 没有票据与会话回执：日志归属受伤玩家、操作号 0、回执为空，崩溃重放只还原状态。
    /// 创造模式下除 [`DamageSource::Command`] 外免伤。玩家不在场、已死亡或点数为 0 时报错，状态不变。
    pub(in super::super) fn hurt(
        &mut self,
        player: PlayerId,
        amount: u32,
        cause: DamageSource,
    ) -> Result<Hurt> {
        self.hurt_with_impact(player, amount, cause, HurtImpact::default())
    }

    /// 同 [`Self::hurt`]，携带受击击退速度与来源坐标。
    pub(in super::super) fn hurt_with_impact(
        &mut self,
        player: PlayerId,
        amount: u32,
        cause: DamageSource,
        impact: HurtImpact,
    ) -> Result<Hurt> {
        let amount = self.shield_absorb(player, amount, cause);
        if amount == 0 {
            return Ok(Hurt::Ignored);
        }
        let plan = self.plan_hurt(player, amount, cause)?;
        if plan.is_empty() {
            return Ok(Hurt::Ignored);
        }
        let now = self.world.now_ms();
        let who = (player, OpId(0), now, Digest(0));
        let done = self.commit_hurt_with(plan, who, Ledger::Server, &[], impact);
        let done = done.map_err(|e| anyhow!("hurt failed: {e}"))?;
        self.armor_retaliate(player, amount, cause);
        Ok(done)
    }
}
