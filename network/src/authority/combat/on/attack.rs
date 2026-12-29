//! `Attack` 命令：核对触达与目标，在宿主副本上结算伤害，提交成功后换入。
//!
//! 伤害取服务端权威手持物，与单机同一张武器表；击倒后移除生物并把这种敌怪的掉落直接放进攻击者的背包。
//! 命中本身只改战斗状态与生物台账，不进交接日志，状态随安全边界落盘；有掉落入包时按玩家域差量落日志。

use super::reach::{reached, too_far};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::death_scatter::table_index;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::{Refusal, RefuseRule};
use anyhow::{anyhow, bail, Context, Result};
use mw_journal::Handoff;
use mw_mod_combat::host::{
    Strike, ATTACK_JITTER_MS, HOUND_KIND, MOB_KINDS, PLAYER_ATTACK_COOLDOWN_MS,
};
use mw_mod_economy::host::horizontal_blocks;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey, Stage};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, Coord};

fn player_stage(
    snap: &(dyn PlayerRead + 'static),
    player: PlayerId,
    ops: Vec<Op>,
) -> Result<PlayerStage> {
    let mut stage = PlayerStage::default();
    for op in ops {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op,
        };
        let checked = PlayerDomain::check(snap, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(snap, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(stage)
}

/// 对某个目标的拒绝。
pub(super) fn about(rule: RefuseRule, actor_id: u64) -> Refusal {
    Refusal {
        object: actor_id,
        ..Refusal::of(rule)
    }
}

/// 创造模式清除敌怪或工作犬；战斗状态在下一步按台账自行清掉。
fn clear(
    st: &mut AuthorityState,
    feet: [f64; 3],
    actor_id: u64,
    seen: Option<[Coord; 3]>,
) -> Result<CommandReceipt> {
    let pose = st
        .wildlife
        .active_of_any(&[&MOB_KINDS[..], &[HOUND_KIND]].concat())
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .ok_or_else(|| about(RefuseRule::TargetGone, actor_id))?;
    let combat = st.combat.as_ref().context("combat")?;
    if !reached(combat, feet, actor_id, pose.pos_mm, seen) {
        bail!(too_far(feet, pose.pos_mm));
    }
    st.wildlife.kill(actor_id);
    let kills = st.combat.as_ref().context("combat")?.host.view().kills;
    Ok(CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: kills,
        placements: 0,
    })
}

/// 工作犬不会死，被打只倒下一分钟；不改任何背包，不进日志。
pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Attack {
        actor_id,
        seen,
        at_ms,
    } = *cmd
    else {
        bail!("not an attack command");
    };
    if st.combat.is_none() {
        bail!("combat unavailable");
    }
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_feet(player));
    let core = snap.core(player.0).context("player missing")?;
    let feet = core.pose.pos;
    let held = core.active().held().map(|s| snap.registry().weapon_key(s));
    // 旁观模式禁止攻击任何实体；创造模式一下清除，不结算伤害和掉落。
    if core.mode == Mode::Spectator {
        bail!(Refusal::of(RefuseRule::NoAccess));
    }
    if core.mode == Mode::Creative {
        return clear(st, feet, actor_id, seen);
    }
    if st.wildlife.is_kind(actor_id, HOUND_KIND) {
        return super::attack_hound::strike_hound(st, player, feet, actor_id, seen);
    }
    let mob = st
        .wildlife
        .active_of_any(&MOB_KINDS)
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .ok_or_else(|| about(RefuseRule::TargetGone, actor_id))?;
    let combat = st.combat.as_ref().context("combat")?;
    if !reached(combat, feet, actor_id, mob.pos_mm, seen) {
        bail!(too_far(feet, mob.pos_mm));
    }
    let chunk = crate::coords::chunk_of_mm(mob.pos_mm);
    let world_now = st.world.now_ms();
    let attacker_pos_mm = feet.map(|v| (v * 1_000.0).round() as Coord);
    let bonus = st.diet_buffs(player).melee_percent();
    let sprinting = st.player_sprinting(player);
    let combat = st.combat.as_mut().context("combat")?;
    let mut draft = combat.host.fork();
    let Some(early) = draft.claim_attack_slot(world_now, player.0, at_ms) else {
        let since = combat.host.since_player_attack(world_now, player.0);
        bail!(Refusal {
            actual: since.unwrap_or(0) as i64,
            limit: (PLAYER_ATTACK_COOLDOWN_MS - ATTACK_JITTER_MS) as i64,
            ..Refusal::of(RefuseRule::Cooldown)
        });
    };
    draft.player_struck(world_now, player.0);
    let last = core.active().held();
    let weapon_spec = last.and_then(|s| snap.registry().weapon_spec(s));
    let weapon_ench = last
        .map(|s| mw_items::enchant_stats::weapon_enchant_state(snap.registry(), s, false).0)
        .unwrap_or_default();
    let since_last_ms = combat.host.since_player_attack(world_now, player.0);
    let bonus = super::attack_sweep::effective_bonus_percent(bonus, &weapon_ench, false);
    let wear = super::wear::sword(held.as_deref());
    let broken = wear
        .as_ref()
        .and_then(|_| super::wear::breaking(snap.registry(), last));
    let nearby_mobs = st.wildlife.active_of_any(&MOB_KINDS);
    let (strike, pushed) = draft.melee_strike_boosted(
        world_now,
        actor_id,
        &mob,
        held.as_deref(),
        attacker_pos_mm,
        mw_mod_combat::host::Swing::new(sprinting, bonus).early(early),
    );
    let sweep = super::attack_sweep::apply_full_charge_sweep(
        &mut draft,
        world_now,
        since_last_ms,
        weapon_spec,
        &weapon_ench,
        actor_id,
        &mob,
        &nearby_mobs,
    );
    let kills = draft.view().kills;
    // 战利品放不下就落在怪倒下的地方，不让满包的玩家打不死怪。
    let mut eco_draft = None;
    let mut spill = Vec::new();
    let loot = match strike {
        Strike::Void => bail!("attack had no effect"),
        Strike::Immune => bail!(about(RefuseRule::Invulnerable, actor_id)),
        Strike::Hit => wear.and_then(|op| player_stage(&snap, player, vec![op]).ok()),
        Strike::Killed { loot, affixes, .. } => {
            let kill_xp = mw_actions::enchant::mob_kill_xp(affixes > 0);
            let mut gives: Vec<_> = wear.into_iter().collect();
            gives.push(Op::AwardXp { amount: kill_xp });
            let spoils = super::suffocate::spoils_of(&st.wildlife, actor_id, loot);
            // 本局物品表里没有的掉落（没装那一类内容包）直接略过。
            let known = spoils
                .into_iter()
                .filter(|(key, _)| snap.registry().id(key).is_some());
            gives.extend(known.map(|(key, count)| Op::Give {
                key: ResKey::plain(key.to_owned()),
                count,
            }));
            // 精英奖励袋：在账本副本上开袋，袋内物品并入同一次入包；入包失败时账本副本不换入。
            let bag = match st.packs.economy.as_ref() {
                Some(eco) if affixes > 0 => {
                    let dist = horizontal_blocks(mob.pos_mm.map(i64::from));
                    Some(
                        eco.elite_bag(world_now, (actor_id, player.0), (affixes, dist), |op| {
                            player_stage(&snap, player, vec![op.clone()]).is_ok()
                        }),
                    )
                }
                _ => None,
            };
            let bag_gives = bag.as_ref().map_or(Vec::new(), |(_, g)| g.clone());
            let with_bag = [gives.clone(), bag_gives].concat();
            match player_stage(&snap, player, with_bag) {
                Ok(stage) => {
                    eco_draft = bag.map(|(ledger, _)| ledger);
                    Some(stage)
                }
                // 整批放不下：逐样入包，进不去的落地；历练照发。精英奖励袋这次不开。
                Err(_) => {
                    let mut fit = Vec::new();
                    for op in gives {
                        let mut tried = fit.clone();
                        tried.push(op.clone());
                        if player_stage(&snap, player, tried).is_ok() {
                            fit.push(op);
                        } else if let Op::Give { key, count } = op {
                            spill.push((key, count));
                        }
                    }
                    player_stage(&snap, player, fit).ok()
                }
            }
        }
    };
    let placements = st
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
            crate::authority::terrain::TERRAIN_ID,
        )
        .map_or(0, |(_, t)| t.placements);
    let receipt = CommandReceipt {
        chunk,
        revision: kills,
        placements,
    };
    let mob_loot = st.server.srv_world.gamerules.do_mob_loot;
    if mob_loot {
        if let Some(stage) = loot.filter(|s| !Stage::is_empty(s)) {
            let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
            st.log_parts(
                Ledger::Command,
                who,
                Handoff::None,
                parts,
                &receipt.encode(),
            )?;
            st.players.commit_stage(stage, world_now);
        }
    }
    if let Some(combat) = st.combat.as_mut() {
        combat.host = draft;
    }
    if let (Some(eco), Some(ledger)) = (st.packs.economy.as_mut(), eco_draft) {
        eco.host = ledger;
    }
    if mob_loot {
        let at = mob.pos_mm.map(|v| v.div_euclid(1_000));
        for (key, count) in spill {
            if let Some(item) = table_index(st, &key).filter(|_| count > 0) {
                st.land_spoil(at, item, count)?;
            }
        }
    }
    if let Strike::Killed { affixes, .. } = strike {
        st.wildlife.kill(actor_id);
        if affixes > 0 {
            crate::authority::quest::watch::signal(st, player, "combat:elite_killed", 1);
        }
    } else {
        st.wildlife.mark_hurt(actor_id);
        if let Some(pose) = pushed {
            st.wildlife.set_pose(actor_id, pose);
        }
    }
    for tid in sweep.hurt {
        st.wildlife.mark_hurt(tid);
    }
    for k in sweep.killed {
        let spoils = super::suffocate::spoils_of(&st.wildlife, k.id, k.loot);
        st.wildlife.kill(k.id);
        if k.affixes > 0 {
            crate::authority::quest::watch::signal(st, player, "combat:elite_killed", 1);
        }
        let _ = st.land_mob_spoils(vec![(k.pos_mm, spoils)]);
    }
    if let Some(name) = broken {
        st.online.chat.tell(player, format!("{name}用坏了"))?;
    }
    Ok(receipt)
}
