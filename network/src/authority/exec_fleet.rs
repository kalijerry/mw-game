//! 载具的命令：出发、坐上驾驶位、离开、停车、放下整车。驾驶时的按键走位置查询，见 `vehicle_query`。
//!
//! 出发和停车只动玩家能改的区块；一格不许动就整辆不动。

use super::command::{AuthorityCommand, CommandReceipt};
use super::decks::{carries, Land};
use super::state::AuthorityState;
use super::terrain::bulk::ChunkEdits;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_actions::reach::{block_reach, check_reach};
use mw_coord::Coord;
use mw_fleet::{Fleet, Heading, Kit, SpaceKey};
use mw_mod_player::PlayerRead;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, CHUNK_SIZE};
use std::cell::RefCell;
use std::collections::BTreeSet;

/// 触达余量：玩家看到的载具比服务端晚一点，开着的时候差得更多。
const REACH_SLACK: f32 = 3.0;

pub(super) fn run_fleet(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let done = apply(st, ticket, who, cmd, now);
    if let Err(e) = &done {
        // 玩家要知道为什么不行。拒绝的回执里带不了文字，下一次位置查询时捎给他。
        st.decks.tell(who.0, e.to_string());
    }
    super::exec_life::settle(st, who, now, done)
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Vehicle { op, id, pos } = *cmd else {
        bail!("not a vehicle command");
    };
    let player = who.0;
    st.ensure_player(player, ticket, now)?;
    let pose = st.player_pose(player).context("刚进场，再点一次")?;
    let feet = pose.feet;
    let eye_h = mw_player::Posture::of(pose.crouching, pose.prone).eye_height();
    let eye = [feet[0], feet[1] + f64::from(eye_h), feet[2]];
    let key = SpaceKey(id);
    let game_now = st.world.now_ms();
    match op {
        0 => {
            check_reach(eye, pos, block_reach() + 1.0).map_err(|_| anyhow!("太远了"))?;
            launch(st, who, BlockPos::new(pos[0], pos[1], pos[2]))
        }
        1 | 3 => {
            let seat = st.decks.seat(key).context("没有这辆载具")?;
            let far = (0..3).map(|i| (seat[i] - eye[i]).powi(2)).sum::<f64>();
            ensure!(
                far.sqrt() <= f64::from(block_reach() + REACH_SLACK),
                "太远了"
            );
            let yard = st.dim.decks.ready(&st.catalog.block_names)?;
            let taken = yard.drivers.get(&key).is_some_and(|d| d.player != player);
            ensure!(!taken, "有人正在开");
            if op == 3 {
                return park(st, who, key);
            }
            yard.seat(key, player, game_now);
            Ok(receipt(st, seat.map(|v| v.floor() as Coord)))
        }
        2 => {
            if let Some(yard) = st.decks.yard.as_mut() {
                yard.leave(player);
            }
            Ok(receipt(st, feet.map(|v| v.floor() as Coord)))
        }
        4 => {
            check_reach(eye, pos, block_reach() + 1.0).map_err(|_| anyhow!("太远了"))?;
            let way = u8::try_from(id).ok().and_then(Heading::from_code);
            let to = (
                BlockPos::new(pos[0], pos[1], pos[2]),
                way.context("bad heading")?,
            );
            deploy(st, who, to)
        }
        _ => bail!("unknown vehicle command"),
    }
}

/// 回执里的区块和计数只作参考，客户端以下一次位置查询看到的为准。
pub(super) fn receipt(st: &AuthorityState, at: [Coord; 3]) -> CommandReceipt {
    CommandReceipt {
        chunk: super::command::chunk_of_block(&at),
        revision: st.decks.revision(),
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    }
}

fn boundary_steps(local: u8) -> &'static [Coord] {
    if local == 0 {
        &[-1, 0]
    } else if i32::from(local) + 1 == CHUNK_SIZE {
        &[0, 1]
    } else {
        &[0]
    }
}

fn launch(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, Digest),
    core: BlockPos,
) -> Result<CommandReceipt> {
    let player = who.0;
    let blocks = st.deck_blocks()?;
    let rides = st.rides_aboard()?;
    let boxes = &st.dim.chests.containers;
    let table = &st.catalog.block_table;
    let yard = st.dim.decks.ready(&st.catalog.block_names)?;
    let catalog = &yard.catalog;
    // 箱子和熔炉带着东西走，其余能右键打开的先停工；上了锁的和内容搬不走的容器不行。
    let idle = RefCell::new(BTreeSet::new());
    let holds = |p: BlockPos, b: BlockId| {
        let at = [p.x, p.y, p.z];
        let carried = table.spec(b).is_some_and(|s| carries(&s));
        let usable = blocks.def(b).is_some_and(|d| d.usable) && !catalog.is_core(b);
        if usable && !carried && rides.get(b.0 as usize) != Some(&true) {
            idle.borrow_mut().insert(b);
        }
        let locked =
            boxes.locks.get(at).is_some_and(|a| a.locked()) || boxes.disposals.get(at).is_some();
        locked || (boxes.get(at).is_some() && !carried)
    };
    let (_, terrain) = st
        .dim
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?;
    let cells = Fleet::reach(&Land(terrain), catalog, core, &holds)?;
    let moved_chunks: BTreeSet<_> = cells.iter().map(|p| p.chunk()).collect();
    ensure!(
        moved_chunks
            .iter()
            .all(|&p| st.grants.can_edit_player(player, p)),
        "这里不许改动"
    );
    let mut around = moved_chunks;
    for p in &cells {
        let local = p.local();
        let (dx, dy, dz) = (
            boundary_steps(local.x),
            boundary_steps(local.y),
            boundary_steps(local.z),
        );
        if dx.len() == 1 && dy.len() == 1 && dz.len() == 1 {
            continue;
        }
        // 出发时还要看邻格是什么，邻格的区块也抄进来。
        let base = p.chunk();
        for &sx in dx {
            for &sy in dy {
                for &sz in dz {
                    if sx != 0 || sy != 0 || sz != 0 {
                        around.insert(ChunkPos::new(base.x + sx, base.y + sy, base.z + sz));
                    }
                }
            }
        }
    }
    let mut world = st.piece_of_world(&around)?;
    let now = st.world.now_ms();
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let from = (core, yard.catalog.ahead(world.block_or_air(core)));
    let (key, moved) = yard
        .fleet
        .launch(&mut world, spaces, &yard.catalog, from, &|_, _| false)?;
    yard.seat(key, player, now);
    let receipt = receipt(st, [core.x, core.y, core.z]);
    st.commit_landed(Some((who, &receipt.encode())), &world, &moved, 0)?;
    // 大船归集和搬运期间模拟线程收不了驾驶员的心跳。
    st.renew_lease(player);
    if let Some(note) = st.idle_note(&idle.into_inner(), &*blocks) {
        st.decks.tell(player, note);
    }
    Ok(receipt)
}

/// 放下手里的整车。物品和新载具记在同一条日志里，崩溃重开后不会两样都有或都没有。
fn deploy(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, Digest),
    (at, heading): (BlockPos, Heading),
) -> Result<CommandReceipt> {
    let player = who.0;
    let snap = st.players.snap(player, st.player_feet(player));
    let core = snap.core(player.0).context("player missing")?;
    let held = core.active().held().context("手里没有整车")?;
    let item = snap.registry().get(held.item).key.clone();
    let plan = mw_vehicle_plan::plan_of(&item).context("手里没有整车")?;
    let blocks = st.deck_blocks()?;
    let kit = Kit::of_plan(plan, &*blocks).context("服务器没有这种载具的部件")?;
    let around: BTreeSet<_> = kit.footprint(at, heading).map(BlockPos::chunk).collect();
    let mine = around.iter().all(|c| st.grants.can_edit_player(player, *c));
    ensure!(mine, "这里不许改动");
    let spent = super::exec_vehicle::stage_item(st, player, &item, false)?;
    let world = st.piece_of_world(&around)?;
    let free = |b| mw_world::fluid::replaceable(&*blocks, b) || blocks.is_liquid(b);
    st.dim.decks.ready(&st.catalog.block_names)?;
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    yard.fleet
        .deploy(&world, spaces, &yard.catalog, &kit, (at, heading), &free)?;
    let receipt = receipt(st, [at.x, at.y, at.z]);
    let part = spent.as_ref().and_then(|s| st.player_part(player, s));
    st.commit_decks(
        Some((who, &receipt.encode())),
        &ChunkEdits::new(),
        part.into_iter().collect(),
    )?;
    if let Some(stage) = spent {
        let now = st.world.now_ms();
        st.players.commit_stage(stage, now);
    }
    Ok(receipt)
}

fn park(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, Digest),
    key: SpaceKey,
) -> Result<CommandReceipt> {
    let mut around = st.decks.landing(key);
    around.retain(|c| st.grants.can_edit_player(who.0, *c));
    ensure!(!around.is_empty(), "这里不许改动");
    let mut world = st.piece_of_world(&around)?;
    let blocks = st.deck_blocks()?;
    let free = |b| mw_world::fluid::replaceable(&*blocks, b) || blocks.is_liquid(b);
    let pre_pose = st.decks.yard.as_ref().and_then(|y| y.fleet.pose(key));
    let pre_placed = st.decks.real_placed(key, st.world.now_ms());
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let parked = yard
        .fleet
        .park(&mut world, spaces, &yard.catalog, key, &free)?;
    yard.drivers.remove(&key);
    let core = parked.core;
    let receipt = receipt(st, [core.x, core.y, core.z]);
    let drops_payload = st.evacuate_spaces_payload(&[(key, pre_pose)]);
    st.commit_landed_with_drops(
        Some((who, &receipt.encode())),
        &world,
        &parked.moved,
        parked.turn,
        drops_payload,
    )?;
    st.evacuate_space_fall(key, pre_placed)?;
    Ok(receipt)
}
