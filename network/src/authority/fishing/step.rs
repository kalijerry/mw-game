//! 服务端钓鱼步进与提竿结算：抛物线浮漂推进、水花轨迹阶段、咬钩提醒、战利品发放与空挥钩拉。

use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::loot::{
    build_catch_key, catch_notice, has_open_sky, pull_hooked_drop, snapshot_block_name,
};
use super::{Cast, Used};
use anyhow::{anyhow, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_coord::Coord;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, Reject};
use mw_sandbox::fishing::{
    is_open_water, roll_catch, step_bobber, BobberHit, BobberState, Line, HOOK_RADIUS_MM,
    MAX_BOBBER_RANGE_MM,
};
use mw_session::PlayerId;
use mw_world::ChunkPos;

/// 从服务端权威位姿推导抛竿出手点（毫米）与视线千分比方向。
pub(super) fn aim_from_player(
    st: &AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> ([Coord; 3], [i64; 3]) {
    let feet = views.player.core(player.0).map_or([0.0; 3], |c| c.pose.pos);
    let eye_mm = [
        (feet[0] * 1_000.0).round() as Coord,
        ((feet[1] + 1.62) * 1_000.0).round() as Coord,
        (feet[2] * 1_000.0).round() as Coord,
    ];
    let dir_milli = match st.player_pose(player) {
        Some(pose) => {
            let (sy, cy) = pose.yaw.sin_cos();
            let (sp, cp) = pose.pitch.sin_cos();
            [
                (sy * cp * 1_000.0).round() as i64,
                (sp * 1_000.0).round() as i64,
                (-cy * cp * 1_000.0).round() as i64,
            ]
        }
        None => [
            pos[0]
                .saturating_mul(1_000)
                .saturating_add(500)
                .saturating_sub(eye_mm[0]),
            pos[1]
                .saturating_mul(1_000)
                .saturating_add(900)
                .saturating_sub(eye_mm[1]),
            pos[2]
                .saturating_mul(1_000)
                .saturating_add(500)
                .saturating_sub(eye_mm[2]),
        ],
    };
    (eye_mm, dir_milli)
}

/// 收竿或咬钩提竿结算：咬钩发分层战利品（含 `ench.v1`），空挥则尝试钩拉附近掉落物或生物。
#[allow(clippy::too_many_arguments)]
pub(super) fn reel_in(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    chunk: ChunkPos,
    quiet: Used,
    cast: Cast,
    now: u64,
) -> Result<Option<Used>> {
    if !cast.line.biting(now) || cast.phase == BobberState::Flying {
        st.tools.angling.casts.remove(&player.0);
        // v1 旧档无浮漂坐标，提前收竿不在世界原点 [0, 0, 0] 误触发钩拉。
        let pulled = if cast.is_legacy() {
            false
        } else {
            let (eye_mm, _) = aim_from_player(st, views, player, pos);
            pull_hooked_drop(st, cast.bobber_mm, eye_mm)
                || st
                    .dim
                    .wildlife
                    .pull_actor_near(cast.bobber_mm, eye_mm, HOOK_RADIUS_MM)
        };
        let msg = if pulled {
            "提竿钩拉到了附近目标！"
        } else {
            "收竿了，什么也没钓到。"
        };
        st.online.chat.tell(player, msg.into())?;
        return Ok(Some(quiet));
    }
    let roll = mw_worldgen::hash::hash3(
        st.tools.angling.seed,
        0xCA7C,
        player.0 as i64,
        now as i64,
        cast.trail_seed as i64,
    );
    let open_water = if cast.is_legacy() {
        false
    } else {
        cast.open_water
    };
    let catch = roll_catch(roll, open_water, cast.luck);
    let key = build_catch_key(catch)?;
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Give { key, count: 1 },
    };
    let checked = match PlayerDomain::check(views.player, &intent) {
        Ok(checked) => checked,
        Err(Reject::NoSpace { .. }) => {
            st.online
                .chat
                .tell(player, "背包已满，无法收下渔获。".into())?;
            return Ok(Some(quiet));
        }
        Err(r) => return Err(anyhow!("{r:?}")),
    };
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    let stages = BaseStages {
        player: stage,
        ..BaseStages::default()
    };
    st.online.chat.tell(player, catch_notice(catch))?;
    st.tools.angling.pending_clear_cast = Some(player);
    Ok(Some(Used::Commit(Box::new(
        super::super::exec_act::Planned {
            outcome: Outcome {
                stages,
                ledger: Ledger::default(),
                pins: Vec::new(),
                touched: Vec::new(),
                output: Vec::new(),
                handoff: None,
            },
            chunk,
        },
    ))))
}

impl AuthorityState {
    /// 每个模拟刻：推进飞行浮漂、触发水花轨迹阶段、咬钩提醒与超时重抛；离线的线保留待重连恢复。
    pub(in crate::authority) fn tick_fishing(&mut self) {
        if self.tools.angling.casts.is_empty() {
            self.tools.angling.last_step_ms = self.dim.world.now_ms();
            return;
        }
        let now = self.dim.world.now_ms();
        let dt_ms = if self.tools.angling.last_step_ms == 0 {
            50
        } else {
            now.saturating_sub(self.tools.angling.last_step_ms).min(200)
        };
        self.tools.angling.last_step_ms = now;
        let online = self.online_players();
        let weather = mw_world::environment::WeatherRegistry::new();
        let raining = self.dim.wildlife.environment().view(&weather).precipitation >= 50;
        let terrain = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
        let names = &self.catalog.block_names;
        let angling = &mut self.tools.angling;
        let mut biting = Vec::new();
        let mut missed = Vec::new();
        let mut drop_cast = Vec::new();
        for (&p, cast) in &mut angling.casts {
            if !online.contains(&p) {
                continue;
            }
            if cast.phase == BobberState::Flying {
                let Some((_, snap)) = terrain.as_ref() else {
                    continue;
                };
                let (pos, vel, hit) = step_bobber(
                    cast.bobber_mm,
                    cast.vel_mm_s,
                    dt_ms,
                    |cell| {
                        snapshot_block_name(snap, names, cell)
                            .is_some_and(|n| n == "base:water" || n.starts_with("base:water:"))
                    },
                    |cell| {
                        let name = snapshot_block_name(snap, names, cell);
                        !matches!(name, None | Some("base:air") | Some("air"))
                            && !name
                                .is_some_and(|n| n == "base:water" || n.starts_with("base:water:"))
                    },
                );
                cast.bobber_mm = pos;
                cast.vel_mm_s = vel;
                match hit {
                    BobberHit::Water(water) => {
                        let open_water = is_open_water(
                            water,
                            |c| snapshot_block_name(snap, names, c),
                            |x, z, y| has_open_sky(snap, names, x, z, y),
                        );
                        let open_rain = raining
                            && has_open_sky(
                                snap,
                                names,
                                water.x,
                                water.z,
                                water.y.saturating_add(1),
                            );
                        let roll =
                            mw_worldgen::hash::hash3(angling.seed, 0xF15, p as i64, now as i64, 3);
                        cast.water = Some(water);
                        cast.open_water = open_water;
                        cast.phase = BobberState::Floating;
                        cast.line = Line::new_with_mods(roll, now, open_rain, cast.lure);
                        cast.trail_seed = roll;
                    }
                    BobberHit::Solid(_) => drop_cast.push(p),
                    BobberHit::None => {
                        if now.saturating_sub(cast.cast_ms) > (MAX_BOBBER_RANGE_MM as u64) / 3 {
                            drop_cast.push(p);
                        }
                    }
                }
                continue;
            }
            if cast.line.missed(now) {
                let open_rain = raining
                    && cast.water.is_some_and(|w| {
                        terrain.as_ref().is_some_and(|(_, snap)| {
                            has_open_sky(snap, names, w.x, w.z, w.y.saturating_add(1))
                        })
                    });
                missed.push((p, open_rain));
            } else if cast.line.biting(now) {
                cast.phase = BobberState::Biting;
                if !cast.told {
                    cast.told = true;
                    biting.push(p);
                }
            } else if cast.line.in_trail(now) {
                cast.phase = BobberState::Trail;
            } else {
                cast.phase = BobberState::Floating;
            }
        }
        for p in drop_cast {
            angling.casts.remove(&p);
        }
        for (p, open_rain) in missed {
            angling.reroll_wait(p, now, open_rain);
        }
        for p in biting {
            if let Err(e) = self
                .online
                .chat
                .tell(PlayerId(p), "有鱼咬钩了，快右键提竿！".into())
            {
                eprintln!("mw-network: fishing notice for player {p} skipped: {e:#}");
            }
        }
    }
}
