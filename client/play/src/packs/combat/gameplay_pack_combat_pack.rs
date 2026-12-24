//! 从 `combat` 拆出：`gameplay_pack_combat_pack`。

use super::*;

impl GameplayPack for CombatPack {
    fn id(&self) -> &'static str {
        COMBAT_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(crate::pack_manifest::COMBAT_MANIFEST)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        crate::packs::registered::content(mw_mod_combat::MANIFEST.id).append_items(catalog)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        actor_regs()
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        self.host = None;
        self.stored = store
            .read_state(COMBAT_STATE_DOMAIN)
            .map_err(|e| e.to_string())?;
        // 壳层读不出（未知版本、截断）在读档时就报错，与旧行为一致。
        if let Some(bytes) = &self.stored {
            validate(bytes)?;
        }
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let bytes = match (&self.host, &self.stored) {
            (Some(host), _) => host.save(),
            // 还没装入就存档：当前布局原样写回；旧布局留着旧域不动，不再写旧格式。
            (None, Some(raw)) if is_current_layout(raw) => raw.clone(),
            _ => return Vec::new(),
        };
        match store.write_state(COMBAT_STATE_DOMAIN, &bytes) {
            Ok(()) => Vec::new(),
            Err(e) => vec![format!("{COMBAT_STATE_DOMAIN}：{e}")],
        }
    }

    fn step_ctx(
        &mut self,
        ctx: &mut PackContext<'_>,
        events: &[WorldEvent],
        time: Interval,
    ) -> bool {
        let _ = self.core(ctx);
        let Some(host) = self.host.as_mut() else {
            return false;
        };
        combat_sites::sync_sites(host, ctx, events);
        let now = ctx.now_ms;
        // 每一步都当成正好在那一刻发生，画面快慢不影响敌怪走多远、何时出手。
        for at in mob_steps(time.from, time.to) {
            ctx.now_ms = at;
            try_spawn_mob(host, ctx);
            step_mob_ai(host, MOB_STEP_MS, ctx);
            step_mob_suffocation(host, MOB_STEP_MS, &mut self.pending_drops, ctx);
            combat_sites::settle_sites(host, ctx);
        }
        ctx.now_ms = now;
        combat_arrows::step(host, time, &mut self.pending_drops, ctx);
        flush_due_drops(&mut self.pending_drops, ctx);
        time.to > time.from
    }

    fn on_shoot(&mut self, shot: &ShotRequest, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        match combat_arrows::shoot(self.core(ctx), shot, ctx) {
            true => InteractionOutcome::Consumed,
            false => InteractionOutcome::Ignored,
        }
    }

    fn on_use_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        let is_hound = ctx
            .actors
            .record(actor_id)
            .is_some_and(|r| ctx.actors.kind_name(r.kind) == Some(HOUND_KIND));
        let Some(held) = ctx.held_key().map(str::to_owned).filter(|_| is_hound) else {
            return InteractionOutcome::Ignored;
        };
        let now = ctx.now_ms;
        match self.core(ctx).feed_hound(now, actor_id, &held) {
            Feed::Void => return InteractionOutcome::Ignored,
            Feed::Reset => ctx.notice(crate::i18n::tr("play.combat.hound_refuses")),
            Feed::Progress(n) => {
                ctx.consume_held(1);
                ctx.notice(crate::i18n::tr_args(
                    "play.combat.hound_fed",
                    &[("n", &n.to_string())],
                ));
            }
            Feed::Tamed => {
                // 只有油脂会被吃掉；已驯服后再递别的东西不扣。
                if held == HOUND_TAME_ITEM {
                    ctx.consume_held(1);
                }
                ctx.notice(crate::i18n::tr("play.combat.hound_tamed"));
            }
        }
        InteractionOutcome::Consumed
    }

    fn on_attack_actor(&mut self, actor_id: u64, ctx: &mut PackContext<'_>) -> InteractionOutcome {
        let Some(rec) = ctx.actors.record(actor_id) else {
            return InteractionOutcome::Ignored;
        };
        // 工作犬不会死亡，被打只倒下一分钟。
        if ctx.actors.kind_name(rec.kind) == Some(HOUND_KIND) {
            let now = ctx.now_ms;
            if self.core(ctx).hurt_hound(now, actor_id) {
                ctx.actors.hurt(actor_id);
                ctx.notice(crate::i18n::tr("play.combat.hound_down"));
            }
            return InteractionOutcome::Consumed;
        }
        if !ctx
            .actors
            .kind_name(rec.kind)
            .is_some_and(|k| MOB_KINDS.contains(&k))
        {
            return InteractionOutcome::Ignored;
        }
        let now = ctx.now_ms;
        let held = ctx.held_key().map(str::to_owned);
        let attacker_pos_mm = ctx
            .player_pos
            .to_array()
            .map(|v| (v * 1_000.0).round() as Coord);
        let swing = mw_mod_combat::host::Swing::new(ctx.player_sprinting, ctx.melee_bonus);
        self.core(ctx).player_struck(now, 0);
        let (strike, pushed) = self.core(ctx).melee_strike_boosted(
            now,
            actor_id,
            &rec.pose,
            held.as_deref(),
            attacker_pos_mm,
            swing,
        );
        match strike {
            Strike::Void | Strike::Immune => {}
            Strike::Hit => {
                ctx.actors.hurt(actor_id);
                if let Some(pose) = pushed {
                    ctx.actors.set_pose(actor_id, pose);
                }
            }
            Strike::Killed {
                loot,
                powder,
                affixes,
            } => {
                ctx.actors.hurt(actor_id);
                finish_kill(
                    actor_id,
                    &rec.pose,
                    loot,
                    powder,
                    affixes,
                    &mut self.pending_drops,
                    ctx,
                );
            }
        }
        InteractionOutcome::Consumed
    }

    fn on_event(&mut self, event: &PackEvent, ctx: &mut PackContext<'_>) {
        let (actor_id, damage, push, force) = match *event {
            PackEvent::Blasted {
                actor_id,
                damage,
                push,
                force,
            } => (actor_id, damage, push, force),
            PackEvent::PlayerRevived => {
                clear_around(ctx, REVIVE_CLEAR_BLOCKS);
                let now = ctx.now_ms;
                return self.core(ctx).player_revived(now, 0, REVIVE_SHELTER_MS);
            }
            PackEvent::EliteKilled { .. } | PackEvent::Shot { .. } => return,
            PackEvent::ArrowInBlock { .. } => return,
            PackEvent::SirenSignal { pos, on } => {
                let now = ctx.now_ms;
                return self.core(ctx).siren_power(now, [pos.x, pos.y, pos.z], on);
            }
        };
        let _ = self.core(ctx);
        let Some(host) = self.host.as_mut() else {
            return;
        };
        let pending = &mut self.pending_drops;
        handle_blasted(host, actor_id, damage, push, force, pending, ctx);
    }

    fn actor_down(&self, actor_id: u64, now_ms: u64) -> bool {
        self.host
            .as_ref()
            .and_then(|h| h.view().later.hounds.get(&actor_id))
            .is_some_and(|hound| hound.is_down(now_ms))
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _w: &World,
        _i: &ItemRegistry,
    ) -> Vec<LookLine> {
        look_lines(self.host.as_ref(), actor_id, kind_name)
    }
    fn combat_elite_target(&self, id: u64, k: &str) -> Option<crate::combat_hud::EliteTargetView> {
        crate::packs::combat_look::elite_target(self.host.as_ref(), id, k)
    }
}
