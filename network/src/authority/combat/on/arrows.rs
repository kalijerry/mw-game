//! 箭：`Shoot` 命令扣箭出手；每步推进，射中敌怪、牲畜或地面。弹道和结算与单机同一份。

mod land;

use super::ground::ServerGround;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::presence::motion;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::{Refusal, RefuseRule};
use anyhow::{anyhow, bail, Context, Result};
use mw_journal::Handoff;
use mw_mod_combat::host::{
    ammo_of, launcher_of, shot_kind, ArrowTier, Ground, ShotEnd, ARROW_KIND, BALL_KIND,
};
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey, Stage};
use mw_runtime::Residency;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, Coord};

/// 站立眼高，与单机一致。
const EYE_HEIGHT: f64 = 1.62;
pub(in crate::authority) fn shoot(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Shoot { dir, held_ms } = *cmd else {
        bail!("not a shoot command");
    };
    if st.combat.is_none() {
        bail!("combat unavailable");
    }
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_feet(player));
    let core = snap.core(player.0).context("player missing")?;
    let launcher = core
        .active()
        .held()
        .and_then(|s| launcher_of(&snap.registry().get(s.item).key))
        .ok_or(Refusal::of(RefuseRule::Missing))?;
    // 弓弩只剩最后一下：射完就坏。
    let last = core.active().held().and_then(|s| {
        let left = snap.registry().tool_durability(s)?.0;
        (left == 1).then(|| snap.registry().get(s.item).name.clone())
    });
    let feet = core.pose.pos;
    let creative = core.mode == Mode::Creative;
    // 从好到差挑一支扣掉；创造模式不扣，按最好的那档有的算。
    let ammo = ammo_of(launcher);
    let taken = ammo.iter().find_map(|&(key, tier)| {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::Take {
                key: ResKey::plain(key.to_owned()),
                count: 1,
            },
        };
        let checked = PlayerDomain::check(&snap, &intent).ok()?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(&snap, &mut stage, &checked.plan).ok()?;
        Some((tier, stage))
    });
    let (tier, stage) = match taken {
        Some((tier, stage)) => (tier, Some(stage).filter(|_| !creative)),
        None if creative => (ammo.last().context("ammo")?.1, None),
        None => bail!(Refusal::of(RefuseRule::Missing)),
    };
    // 扣箭和弓弩的磨损记在同一笔账上；创造模式都不扣。
    let durable = core
        .active()
        .held()
        .is_some_and(|s| snap.registry().tool_durability(s).is_some());
    let stage = stage.and_then(|mut stage| {
        if !durable {
            return Some(stage);
        }
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::WearHeld { amount: 1 },
        };
        let checked = PlayerDomain::check(&snap, &intent).ok()?;
        PlayerDomain::apply(&snap, &mut stage, &checked.plan).ok()?;
        Some(stage)
    });
    let broken = last.filter(|_| stage.is_some());
    let world_now = st.world.now_ms();
    // 蹲、趴时眼睛低下去，箭从客户端准星所在的高度出。
    let height = st
        .player_pose(player)
        .map_or(EYE_HEIGHT, |pose| motion::eye_height(&pose));
    let eye = [feet[0], feet[1] + height, feet[2]].map(|v| (v * 1_000.0).round() as Coord);
    let host = &st.combat.as_ref().context("combat")?.host;
    if let Some(wait) = host.shot_wait(world_now, player.0) {
        bail!(Refusal {
            actual: wait as i64,
            ..Refusal::of(RefuseRule::Cooldown)
        });
    }
    let mut draft = host.fork();
    let (arrow, pose) = draft
        .loose(
            world_now,
            player.0,
            launcher,
            tier,
            u64::from(held_ms),
            eye,
            dir.map(i64::from),
        )
        .context("not drawn yet")?;
    let receipt = CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: draft.view().kills,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    if let Some(stage) = stage.filter(|s| !Stage::is_empty(s)) {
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
    let id = st
        .wildlife
        .spawn_with(shot_kind(tier), pose.pos_mm, Residency::Ephemeral)
        .ok_or_else(|| anyhow!("arrow kind missing"))?;
    st.wildlife.freeze(id);
    st.wildlife.set_pose(id, pose);
    draft.track_arrow(id, arrow);
    st.combat.as_mut().context("combat")?.host = draft;
    if let Some(name) = broken {
        st.online.chat.tell(player, format!("{name}用坏了"))?;
    }
    Ok(receipt)
}

impl AuthorityState {
    /// 由发射器等方块射出一支箭（沿用满蓄力弓速与伤害，`owner = 0`）。
    pub(in crate::authority) fn shoot_block_arrow(
        &mut self,
        tier: ArrowTier,
        origin_mm: [Coord; 3],
        dir: [i64; 3],
    ) -> bool {
        let Some(combat) = self.combat.as_mut() else {
            return false;
        };
        let (arrow, pose) = combat.host.loose_from_block(tier, origin_mm, dir);
        let Some(id) =
            self.wildlife
                .spawn_with(shot_kind(tier), pose.pos_mm, Residency::Ephemeral)
        else {
            return false;
        };
        self.wildlife.freeze(id);
        self.wildlife.set_pose(id, pose);
        if let Some(combat) = self.combat.as_mut() {
            combat.host.track_arrow(id, arrow);
        }
        true
    }

    /// 箭飞 `dt_ms`。没人认领的箭个体（开档时留下的）一并清掉。
    pub(super) fn step_arrows(&mut self, dt_ms: u64) -> Result<()> {
        let Some(combat) = self.combat.as_ref() else {
            return Ok(());
        };
        let stray: Vec<u64> = self
            .wildlife
            .active_of(ARROW_KIND)
            .into_iter()
            .chain(self.wildlife.active_of(BALL_KIND))
            .map(|(id, _)| id)
            .filter(|&id| !combat.host.tracks_arrow(id))
            .collect();
        let flying = combat.host.arrows_in_flight();
        for id in stray {
            self.wildlife.despawn(id);
        }
        self.release_arrows(dt_ms)?;
        if !flying {
            return Ok(());
        }
        let targets = self.shot_targets();
        let Some(combat) = self.dim.combat.as_mut() else {
            return Ok(());
        };
        let (_, terrain) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let ground = ServerGround {
            terrain,
            flags: &combat.flags,
            hulls: &combat.hulls,
            penalty: 0,
        };
        // 没载入的地方当作挡住。
        let solid = |c: [Coord; 3]| ground.cell(c).is_none_or(|cell| cell.solid);
        let flights = combat.host.fly_arrows(dt_ms, &solid, &targets);
        for flight in flights {
            match flight.end {
                None => self.wildlife.set_pose(flight.actor_id, flight.pose),
                Some(end) => {
                    if matches!(end, ShotEnd::Block { .. }) && flight.arrow.tier != ArrowTier::Ball
                    {
                        self.wildlife.set_pose(flight.actor_id, flight.pose);
                    } else {
                        self.wildlife.despawn(flight.actor_id);
                    }
                    self.land_arrow(&flight, end)?;
                }
            }
        }
        Ok(())
    }
}
