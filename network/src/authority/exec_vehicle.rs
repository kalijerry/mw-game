//! 载具命令：放置与上鞍扣手持物，收回放进背包，上下车只改内存里的乘坐关系。

mod cart_ops;

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::wildlife::LATE;
use crate::authority::Refusal;
use anyhow::{bail, ensure, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_transport::{
    cart_kind_of_item, flip_yaw, is_cart_kind, is_rideable_cart, item_of, BOAT_KIND, CART_KIND,
    MOUNT_HOST_KIND, MOUNT_KIND,
};
use mw_world::{BlockPos, Coord};

/// 触达余量：玩家与载具的位姿各有一刻的滞后，载具本身也有宽度。
const REACH_SLACK: f32 = 2.0;

/// 玩家此刻面朝的方向（实体朝向，毫度）：新放下的船、车和上好鞍的坐骑按它摆。
fn facing_mdeg(st: &AuthorityState, player: PlayerId) -> i32 {
    st.player_pose(player).map_or(0, |p| {
        (flip_yaw(p.yaw).to_degrees() * 1000.0).round() as i32 % 360_000
    })
}

/// `at` 所在格往下 `down` 处的方块名。
fn block_below(st: &AuthorityState, at: [f64; 3], down: f64) -> Option<&str> {
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let c = [at[0], at[1] - down, at[2]].map(|v| v.floor() as Coord);
    let p = BlockPos::new(c[0], c[1], c[2]);
    let id = terrain.chunks.get(&p.chunk())?.get(p.local());
    st.catalog
        .block_names
        .get(id.0 as usize)
        .map(String::as_str)
}

/// 这个船底位置下面是不是水。
pub(super) fn afloat(st: &AuthorityState, feet: [f64; 3]) -> bool {
    [0.0, 0.5]
        .into_iter()
        .any(|d| block_below(st, feet, d).is_some_and(|n| n.starts_with("base:water")))
}

/// 这个车底位置是不是在铁轨上（上下坡时车底会比轨面高出不到一格）。
pub(super) fn on_rail(st: &AuthorityState, feet: [f64; 3]) -> bool {
    [0.0, 1.0]
        .into_iter()
        .any(|d| block_below(st, feet, d).is_some_and(mw_sandbox::rail::is_rail_block))
}

pub(super) fn run_vehicle(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = apply(st, ticket, (player, op, now, digest), cmd);
    super::exec_life::settle(st, who, now, done)
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Boat { op, id, pos_mm } = *cmd else {
        bail!("not a boat command");
    };
    st.ensure_player(player, ticket, now)?;
    let feet = st.player_feet(player).context("not placed yet")?;
    let (kind, at) = match op {
        0 => (BOAT_KIND.to_owned(), pos_mm),
        4 => {
            let held = st
                .players
                .core(player)
                .and_then(|c| c.active().held())
                .map(|s| st.players.registry().get(s.item).key.clone());
            let k = held
                .as_deref()
                .and_then(|key| cart_kind_of_item(key.strip_prefix("base:").unwrap_or(key)))
                .unwrap_or(CART_KIND);
            (k.to_owned(), pos_mm)
        }
        5 => {
            let at = st.saddle_target(id).context("cannot saddle this animal")?;
            (MOUNT_KIND.to_owned(), at)
        }
        _ => {
            let (kind, pose) = st.wildlife.vehicle(id).context("no such vehicle")?;
            (kind, pose.pos_mm)
        }
    };
    let item = item_of(&kind).context("not a vehicle")?;
    if op != 2 {
        let dist = (0..3)
            .map(|k| (at[k] as f64 / 1000.0 - feet[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        // 上去的人不等点头就走了，命令到得晚时已经不在原处。
        let late = if op == 1 { LATE } else { 0.0 };
        ensure!(
            dist <= f64::from(block_reach() + REACH_SLACK + late),
            Refusal::reach(dist, f64::from(block_reach() + REACH_SLACK + late))
        );
    }
    let receipt = CommandReceipt {
        chunk: crate::coords::chunk_of_mm(at),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    // 别人坐着（且还在船边）时不能上也不能收。
    let taken = st.wildlife.riders_of(id).into_iter().any(|p| {
        p != player.0
            && st
                .player_feet(PlayerId(p))
                .is_some_and(|f| (0..3).all(|k| (f[k] - at[k] as f64 / 1000.0).abs() < 3.0))
    });
    match op {
        0 | 4 => {
            let spot = at.map(|v| v as f64 / 1000.0);
            let fits = if is_cart_kind(&kind) {
                on_rail(st, spot)
            } else {
                super::presence::clear(st, ticket, spot, spot)
            };
            ensure!(fits, "cannot place here");
            change_item(st, who, item, false, &receipt)?;
            let yaw = facing_mdeg(st, player);
            let spawned = st
                .wildlife
                .spawn_vehicle(&kind, at, yaw)
                .context("spawn refused")?;
            if is_cart_kind(&kind) {
                let items = st.chests.items().clone();
                st.wildlife.carts.ensure(spawned, &kind, &items);
            }
        }
        5 => {
            change_item(st, who, item, false, &receipt)?;
            let yaw = facing_mdeg(st, player);
            st.wildlife
                .spawn_vehicle(&kind, at, yaw)
                .context("spawn refused")?;
            st.wildlife.despawn(id);
        }
        1 => {
            ensure!(!taken, "vehicle is taken");
            ensure!(
                !is_cart_kind(&kind) || is_rideable_cart(&kind),
                "cart is not rideable"
            );
            // 会动甲板上的坐骑和船可以骑乘，矿车仍须停稳放回地面。
            ensure!(
                mw_passengers::rideable_on_deck(&kind) || !st.wildlife.carried(id),
                "vehicle is on a moving deck"
            );
            st.wildlife.set_rider(player.0, Some(id));
        }
        2 => st.wildlife.leave_vehicle(player.0),
        6..=8 => {
            cart_ops::interact_cart(st, who, (op, id, &kind), &receipt)?;
        }
        _ => {
            ensure!(!taken, "vehicle is taken");
            let scatter = cart_ops::plan_cart_scatter(st, id, at)?;
            let player_stage = stage_item(st, player, item, true)?;
            let mut parts = Vec::new();
            if let Some(stage) = player_stage.as_ref() {
                parts.extend(st.player_part(player, stage));
            }
            let drops_cmd = match scatter {
                Some(payload) => {
                    let rev = st
                        .world
                        .revision(mw_mod_drops::DROPS_ID)
                        .context("drops domain unavailable")?;
                    let op_no = rev + 1;
                    parts.push(st.world_part(
                        mw_mod_drops::DROPS_ID,
                        (super::writers::CARTS, op_no),
                        &payload,
                    ));
                    Some((rev, op_no, payload))
                }
                None => None,
            };
            let logged = if parts.is_empty() {
                st.empty_logged()
            } else {
                st.log_parts(
                    Ledger::Command,
                    who,
                    Handoff::None,
                    parts,
                    &receipt.encode(),
                )?
            };
            if let Some((expected_revision, op_no, payload)) = drops_cmd {
                if let Err(e) = st.world.submit(mw_runtime::RawCmd {
                    target: mw_mod_drops::DROPS_ID.into(),
                    player: super::writers::CARTS,
                    op: op_no,
                    expected_revision,
                    payload,
                }) {
                    st.void_logged(logged, who.0, who.1, now);
                    return Err(anyhow::anyhow!("cart scatter failed: {e:?}"));
                }
            }
            if let Some(stage) = player_stage {
                st.players.commit_stage(stage, st.world.now_ms());
            }
            st.wildlife.carts.remove(id);
            st.wildlife.set_rider(player.0, None);
            st.wildlife.despawn(id);
            if kind == MOUNT_KIND {
                // 取下鞍，牲畜还在原处；没装畜牧包时这个种类不存在，什么也不生成。
                st.wildlife.spawn_kind(MOUNT_HOST_KIND, at);
            }
        }
    }
    Ok(receipt)
}

/// 生存模式下扣掉或放回一件载具物品并记日志；创造模式不动背包。
fn change_item(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    item: &str,
    give: bool,
    receipt: &CommandReceipt,
) -> Result<()> {
    let player = who.0;
    let Some(stage) = stage_item(st, player, item, give)? else {
        return Ok(());
    };
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let world_now = st.world.now_ms();
    st.players.commit_stage(stage, world_now);
    Ok(())
}

/// 扣掉手里或放回一件 `item` 的暂存，还没记日志也没生效。创造模式不动背包，为 `None`。
pub(super) fn stage_item(
    st: &AuthorityState,
    player: PlayerId,
    item: &str,
    give: bool,
) -> Result<Option<PlayerStage>> {
    let snap = st.players.snap(player, st.player_feet(player));
    let core = snap.core(player.0).context("player missing")?;
    if core.mode == Mode::Creative {
        return Ok(None);
    }
    if !give {
        let held = core.active().held().map(|s| snap.registry().get(s.item));
        ensure!(held.is_some_and(|d| d.key == item), "item not in hand");
    }
    let key = ResKey::plain(item.to_owned());
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: if give {
            Op::Give { key, count: 1 }
        } else {
            Op::Take { key, count: 1 }
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    Ok(Some(stage))
}
