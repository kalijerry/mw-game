//! 可投掷雪球与鸡蛋的确定性结算（无墙钟、无线程、提交后生效）。
//! 雪球命中生态生物施加强击退与受击闪烁；鸡蛋落地有 1/8 确定性概率孵化出幼鸡。

use super::super::base_ecology::mix64;
use super::rules::{is_base_ecology_kind, EGG_ITEM, SNOWBALL_ITEM};
use crate::authority::combat::base_combat::base_knockback_mm_s;
use crate::authority::command::CommandReceipt;
use crate::authority::exec_act::Planned;
use crate::authority::fishing::{PostUse, Used};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_runtime::{ActorPose, Residency};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

const MAX_THROW_STEPS: usize = 32;
const THROW_STEP_M: f64 = 0.5;
const THROW_KB_MM_S: (i32, i32) = (3_200, 1_800);
const EGG_HATCH_MOD: u64 = 8;

/// 投掷物品类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::authority) enum ThrownKind {
    Snowball,
    Egg,
}

/// 纯函数判定投掷鸡蛋是否孵化（约 1/8 确定性概率）。
pub(in crate::authority) fn egg_should_hatch(
    seed: u64,
    player_id: u64,
    seq: u64,
    cell: [Coord; 3],
) -> bool {
    let h = mix64(
        seed ^ mix64(player_id)
            ^ mix64(seq.wrapping_mul(0x517c_c1b7_2722_0a95))
            ^ mix64(cell[0] as u64)
            ^ mix64((cell[1] as u64).rotate_left(21))
            ^ mix64((cell[2] as u64).rotate_left(42)),
    );
    h.is_multiple_of(EGG_HATCH_MOD)
}

/// 沿玩家视线步进计算确定性落点与命中的纯底座生态生物（跳过载具、村民等非生态实体）。
pub(super) fn trace_throw(
    st: &AuthorityState,
    views: &BaseViews<'_>,
    eye: [f64; 3],
    dir: [f64; 3],
) -> ([Coord; 3], Option<u64>) {
    let actors = st.dim.wildlife.active_actors_all();
    let mut last_air = eye.map(|v| v.floor() as Coord);
    for step in 1..=MAX_THROW_STEPS {
        let t = step as f64 * THROW_STEP_M;
        let p = [
            eye[0] + dir[0] * t,
            eye[1] + dir[1] * t,
            eye[2] + dir[2] * t,
        ];
        let hit_actor = actors
            .iter()
            .filter(|(_, kind, _)| is_base_ecology_kind(kind))
            .find_map(|(id, _, pos_mm)| {
                let ax = pos_mm[0] as f64 / 1_000.0;
                let ay = pos_mm[1] as f64 / 1_000.0 + 0.6;
                let az = pos_mm[2] as f64 / 1_000.0;
                let d2 = (p[0] - ax).powi(2) + (p[1] - ay).powi(2) + (p[2] - az).powi(2);
                (d2 <= 0.75 * 0.75).then_some(*id)
            });
        if hit_actor.is_some() {
            return (p.map(|v| v.floor() as Coord), hit_actor);
        }
        let cell = p.map(|v| v.floor() as Coord);
        if views.terrain.solid(cell) {
            return (last_air, None);
        }
        last_air = cell;
    }
    (last_air, None)
}

/// 右键手持雪球或鸡蛋时接手投掷；提交消耗成功后才执行击退或孵化。
pub(in crate::authority) fn plan_throw(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    let held_key = views.player.registry().get(held.item).key.clone();
    let bare = held_key.strip_prefix("base:").unwrap_or(&held_key);
    let kind = match bare {
        SNOWBALL_ITEM => ThrownKind::Snowball,
        EGG_ITEM => ThrownKind::Egg,
        _ => return Ok(None),
    };
    let [cx, cy, cz] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    if expect_rev != 0 && views.terrain.chunk_rev([cx, cy, cz]) != Some(expect_rev) {
        anyhow::bail!("stale chunk revision");
    }
    let eye = views.eye(player.0).context("player missing")?;
    let dir = match st.player_pose(player) {
        Some(pose) => {
            let (sy, cy) = f64::from(pose.yaw).sin_cos();
            let (sp, cp) = f64::from(pose.pitch).sin_cos();
            [sy * cp, sp, -cy * cp]
        }
        None => {
            let dx = pos[0] as f64 + 0.5 - eye[0];
            let dy = pos[1] as f64 + 0.5 - eye[1];
            let dz = pos[2] as f64 + 0.5 - eye[2];
            let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0);
            [dx / len, dy / len, dz / len]
        }
    };
    let (impact, hit_actor) = trace_throw(st, views, eye, dir);
    let post = PostUse::Throw {
        player,
        kind,
        impact,
        hit_actor,
        dir,
    };
    if st.creative(player) {
        post.apply(st);
        let (revision, placements) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map(|(rev, t)| (rev, t.placements))
            .context("terrain unavailable")?;
        return Ok(Some(Used::Quiet(CommandReceipt {
            chunk: ChunkPos::new(cx, cy, cz),
            revision,
            placements,
        })));
    }
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::TakeSlot {
            slot: u16::try_from(active.selected).context("slot")?,
            key: ResKey::plain(held_key),
            count: 1,
        },
    };
    let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
    let mut stages = BaseStages::default();
    let mut pstage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut pstage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    stages.player = pstage;
    let planned = Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: ChunkPos::new(cx, cy, cz),
    };
    Ok(Some(Used::CommitThen(Box::new(planned), Box::new(post))))
}

/// 在投掷物品扣除提交成功后落地击退与鸡蛋孵化副作用。
pub(in crate::authority) fn apply_throw(
    st: &mut AuthorityState,
    player: PlayerId,
    kind: ThrownKind,
    impact: [Coord; 3],
    hit_actor: Option<u64>,
    dir: [f64; 3],
) {
    if let Some(actor_id) = hit_actor {
        let is_eco = st
            .dim
            .wildlife
            .kind_name(actor_id)
            .is_some_and(|kind| is_base_ecology_kind(&kind));
        if is_eco {
            if let Some(rec) = st.dim.wildlife.actor_record(actor_id) {
                let target_cell = rec.pose.pos_mm.map(|v| v.div_euclid(1_000));
                if st.claims_allow_edit(player, target_cell) {
                    let kb = base_knockback_mm_s(dir[0], dir[2], THROW_KB_MM_S.0, THROW_KB_MM_S.1);
                    let next = ActorPose {
                        vel_mm_s: [kb[0], rec.pose.vel_mm_s[1].max(kb[1]), kb[2]],
                        ..rec.pose
                    };
                    st.dim.wildlife.mark_hurt(actor_id);
                    st.dim.wildlife.stride(actor_id, next);
                }
            }
        }
    }
    if kind == ThrownKind::Egg && st.claims_allow_edit(player, impact) {
        let seed = st.server.world_info.0 as u64;
        let eco = st.dim.wildlife.ecology_mut();
        let seq = eco.throw_counter;
        eco.throw_counter = seq.wrapping_add(1);
        eco.rev = eco.rev.wrapping_add(1);
        if egg_should_hatch(seed, player.0, seq, impact) {
            let pos_mm = [
                impact[0] * 1_000 + 500,
                impact[1] * 1_000,
                impact[2] * 1_000 + 500,
            ];
            let now_ms = st.dim.world.now_ms();
            if let Some(child_id) =
                st.dim
                    .wildlife
                    .spawn_with("base:farm_fowl", pos_mm, Residency::Persistent)
            {
                st.dim
                    .wildlife
                    .ecology_mut()
                    .adopt(child_id, "base:farm_fowl", now_ms);
                st.dim.wildlife.ecology_mut().mark_baby(child_id, now_ms);
                let _ = st
                    .online
                    .chat
                    .tell(player, "鸡蛋孵化出了一只幼鸡！".to_owned());
            }
        }
    }
}
