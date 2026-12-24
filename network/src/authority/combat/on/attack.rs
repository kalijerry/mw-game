//! `Attack` 命令：核对触达与目标，在宿主副本上结算伤害，提交成功后换入。
//!
//! 伤害取服务端权威手持物，与单机同一张武器表；击倒后移除生物并把骨头直接放进攻击者的背包。
//! 命中本身只改战斗状态与生物台账，不进交接日志，状态随安全边界落盘；有骨头入包时按玩家域差量落日志。

use super::CombatServer;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::death_scatter::table_index;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::{Refusal, RefuseRule};
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_combat::host::{
    Strike, ATTACK_JITTER_MS, BONE_ITEM, HOUND_KIND, MOB_KINDS, PLAYER_ATTACK_COOLDOWN_MS,
    SHOCK_POWDER_ITEM,
};
use mw_mod_economy::host::horizontal_blocks;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey, Stage};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, Coord};

/// 触达余量：攻击者位姿与生物位姿各有一刻的滞后，比方块触达多放宽一格。
const REACH_SLACK: f32 = 1.0;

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

/// 脚底到脚底的距离：身高相近，免得依赖眼高常量。
pub(super) fn within_reach(feet: [f64; 3], pos_mm: [Coord; 3]) -> bool {
    distance(feet, pos_mm) <= f64::from(block_reach() + REACH_SLACK)
}

fn distance(feet: [f64; 3], pos_mm: [Coord; 3]) -> f64 {
    let gap = |k: usize| pos_mm[k] as f64 / 1_000.0 - feet[k];
    (0..3).map(|k| gap(k).powi(2)).sum::<f64>().sqrt()
}

/// 够不着时给出脚底到目标现在位置的距离与上限。
fn too_far(feet: [f64; 3], pos_mm: [Coord; 3]) -> Refusal {
    let limit = f64::from(block_reach() + REACH_SLACK);
    Refusal::reach(distance(feet, pos_mm), limit)
}

/// 对某个目标的拒绝。
fn about(rule: RefuseRule, actor_id: u64) -> Refusal {
    Refusal {
        object: actor_id,
        ..Refusal::of(rule)
    }
}

/// 现在够得着，或刚才（玩家画面里看到它的时候）够得着。
pub(super) fn reached(combat: &CombatServer, feet: [f64; 3], id: u64, now_at: [Coord; 3]) -> bool {
    within_reach(feet, now_at) || combat.trail.recent(id).any(|p| within_reach(feet, p))
}

/// 创造模式清除敌怪或工作犬；战斗状态在下一步按台账自行清掉。
fn clear(st: &mut AuthorityState, feet: [f64; 3], actor_id: u64) -> Result<CommandReceipt> {
    let pose = st
        .wildlife
        .active_of_any(&[&MOB_KINDS[..], &[HOUND_KIND]].concat())
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .ok_or_else(|| about(RefuseRule::TargetGone, actor_id))?;
    let combat = st.combat.as_ref().context("combat")?;
    if !reached(combat, feet, actor_id, pose.pos_mm) {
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
fn strike_hound(
    st: &mut AuthorityState,
    player: PlayerId,
    feet: [f64; 3],
    actor_id: u64,
) -> Result<CommandReceipt> {
    let hound = st
        .wildlife
        .active_of(HOUND_KIND)
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .ok_or_else(|| about(RefuseRule::TargetGone, actor_id))?;
    let now = st.world.now_ms();
    let combat = st.combat.as_mut().context("combat")?;
    if !reached(combat, feet, actor_id, hound.pos_mm) {
        bail!(too_far(feet, hound.pos_mm));
    }
    if !combat.host.hurt_hound(now, actor_id) {
        bail!("attack had no effect");
    }
    st.wildlife.mark_hurt(actor_id);
    st.wildlife.mark_down(actor_id);
    let _ = st
        .chat
        .tell(player, "工作犬倒下了，一分钟后恢复".to_owned());
    Ok(CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: st.combat.as_ref().context("combat")?.host.view().kills,
        placements: 0,
    })
}

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Attack { actor_id } = *cmd else {
        bail!("not an attack command");
    };
    if st.combat.is_none() {
        bail!("combat unavailable");
    }
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_feet(player));
    let core = snap.core(player.0).context("player missing")?;
    let feet = core.pose.pos;
    let held = core
        .active()
        .held()
        .map(|s| snap.registry().get(s.item).key.clone());
    // 创造模式一下清除，不结算伤害和掉落。
    if core.mode == Mode::Creative {
        return clear(st, feet, actor_id);
    }
    if st.wildlife.is_kind(actor_id, HOUND_KIND) {
        return strike_hound(st, player, feet, actor_id);
    }
    let mob = st
        .wildlife
        .active_of_any(&MOB_KINDS)
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .ok_or_else(|| about(RefuseRule::TargetGone, actor_id))?;
    let combat = st.combat.as_ref().context("combat")?;
    if !reached(combat, feet, actor_id, mob.pos_mm) {
        bail!(too_far(feet, mob.pos_mm));
    }
    let chunk = crate::coords::chunk_of_mm(mob.pos_mm);
    let world_now = st.world.now_ms();
    let attacker_pos_mm = feet.map(|v| (v * 1_000.0).round() as Coord);
    let bonus = st.diet_buffs(player).melee_percent();
    let sprinting = st.player_sprinting(player);
    let combat = st.combat.as_mut().context("combat")?;
    let mut draft = combat.host.fork();
    if !draft.claim_attack_slot(world_now, player.0) {
        let since = combat.host.since_player_attack(world_now, player.0);
        bail!(Refusal {
            actual: since.unwrap_or(0) as i64,
            limit: (PLAYER_ATTACK_COOLDOWN_MS - ATTACK_JITTER_MS) as i64,
            ..Refusal::of(RefuseRule::Cooldown)
        });
    }
    draft.player_struck(world_now, player.0);
    let (strike, pushed) = draft.melee_strike_boosted(
        world_now,
        actor_id,
        &mob,
        held.as_deref(),
        attacker_pos_mm,
        mw_mod_combat::host::Swing::new(sprinting, bonus).early(ATTACK_JITTER_MS),
    );
    let kills = draft.view().kills;
    // 战利品放不下就落在怪倒下的地方，不让满包的玩家打不死怪。
    let mut eco_draft = None;
    let mut spill = Vec::new();
    let loot = match strike {
        Strike::Void => bail!("attack had no effect"),
        Strike::Immune => bail!(about(RefuseRule::Invulnerable, actor_id)),
        Strike::Hit => None,
        Strike::Killed {
            loot,
            powder,
            affixes,
        } => {
            let kill_xp = mw_actions::enchant::mob_kill_xp(affixes > 0);
            let mut gives = vec![
                Op::Give {
                    key: ResKey::plain(BONE_ITEM.to_owned()),
                    count: loot,
                },
                Op::AwardXp { amount: kill_xp },
            ];
            if powder > 0 {
                gives.push(Op::Give {
                    key: ResKey::plain(SHOCK_POWDER_ITEM.to_owned()),
                    count: powder,
                });
            }
            // 精英奖励袋：在账本副本上开袋，袋内物品并入同一次入包；入包失败时账本副本不换入。
            let bag = match st.economy.as_ref() {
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
    if let Some(combat) = st.combat.as_mut() {
        combat.host = draft;
    }
    if let (Some(eco), Some(ledger)) = (st.economy.as_mut(), eco_draft) {
        eco.host = ledger;
    }
    let at = mob.pos_mm.map(|v| v.div_euclid(1_000));
    for (key, count) in spill {
        if let Some(item) = table_index(st, &key).filter(|_| count > 0) {
            st.land_spoil(at, item, count)?;
        }
    }
    if matches!(strike, Strike::Killed { .. }) {
        st.wildlife.kill(actor_id);
    } else {
        st.wildlife.mark_hurt(actor_id);
        if let Some(pose) = pushed {
            st.wildlife.set_pose(actor_id, pose);
        }
    }
    Ok(receipt)
}
