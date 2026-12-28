//! 工程命令：在指挥台前圈地下令或撤销，在多方块控制器前派人按图搭建（创造模式整座直接放）。
//! 核对人在台前、仓归他用、料能拿来填，再把任务交给工程队。
//!
//! 这里不改地形也不扣料，只排任务，所以没有交接日志。每一格动手时还会再核对一次权限。
//! 下令成不成都用只有本人看得到的公告说明，被拒的命令照常封存为未执行。

mod gate;

use super::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_command::Area;
use mw_construct::BuildPlan;
use mw_coord::{coord, Coord};
use mw_crew::{plan, survey_top, Job, Order, Task, MAX_TASKS, SURVEY_DEPTH};
use mw_factory_host::hall_prints_of;
use mw_mod_player::Mode;
use mw_runtime::action::PlaceGate;
use mw_sandbox::mapping::item_for_block;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use std::collections::BTreeSet;

use gate::{at_post, creative, has_builder, near, own_depot};

/// 一条命令最多圈多少列，免得一次找地面拖慢整个服务器。
const MAX_COLUMNS: i32 = 16_384;

pub(super) fn run_crew(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let player = who.0;
    let done = apply(st, ticket, player, cmd, now);
    let text = match &done {
        Ok((_, text)) => text.clone(),
        Err(why) => format!("没有下达：{why}"),
    };
    st.online.chat.tell(player, text)?;
    super::exec_life::settle(st, who, now, done.map(|(receipt, _)| receipt))
}

/// 核对并派工，给出回执和要告诉玩家的话。
fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<(CommandReceipt, String)> {
    let AuthorityCommand::Crew { post, order } = cmd else {
        bail!("不是工程命令");
    };
    st.ensure_player(player, ticket, now)?;
    let build = matches!(order, Order::Build | Order::BuildHall | Order::Raise { .. });
    if build {
        near(st, player, *post)?;
    } else {
        at_post(st, player, *post)?;
    }
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    let marks = match order {
        Order::Cancel => {
            let text = match st.crew_cancel(player) {
                0 => "没有进行中的工程".to_owned(),
                n => format!("已撤销工程，剩 {n} 格没做"),
            };
            return Ok((receipt, text));
        }
        Order::ToggleKeep => {
            let text = match st.crew_toggle_keep(player) {
                true => "走开后继续施工：开",
                false => "走开后继续施工：关",
            };
            return Ok((receipt, text.to_owned()));
        }
        Order::Work(marks) => marks.as_slice(),
        Order::Build | Order::BuildHall | Order::Raise { .. } => &[],
    };
    if build {
        // 创造模式不要工程仓和飞行机，整座直接放下；生存照旧先找仓。
        let depot = if creative(st, player) {
            None
        } else {
            let raise = matches!(order, Order::Raise { .. });
            let from = if raise { "终端" } else { "控制器" };
            Some(own_depot(st, player, *post, from)?)
        };
        let plan = match *order {
            Order::Raise { print, turn } => hall(st, *post, print, turn)?,
            _ => structure(st, *post, *order == Order::BuildHall)?,
        };
        if let Some(depot) = depot {
            has_builder(st, depot)?;
        }
        may_build(st, player, &plan)?;
        let Some(depot) = depot else {
            let text = format!("创造模式直接搭建，共 {} 格", plan.cells().len());
            st.crew_instant(player, *post, plan)?;
            return Ok((receipt, text));
        };
        let text = format!("已派飞行机搭建，共 {} 格", plan.cells().len());
        st.crew_build(player, depot, plan)?;
        return Ok((receipt, text));
    }
    let depot = own_depot(st, player, *post, "指挥台")?;
    let tasks = survey(st, player, depot, marks)?;
    if tasks.is_empty() {
        bail!("圈出的地方没有可做的，或者不归你编辑");
    }
    if tasks.len() + st.crew_remaining(player) > MAX_TASKS {
        bail!("任务太多了，先等已有的做完");
    }
    let material = if tasks.iter().any(|t| t.fill) {
        Some(material(st, player)?)
    } else {
        None
    };
    let text = format!("已派出工程单位，共 {} 格", tasks.len());
    st.crew_dispatch(player, depot, tasks, material);
    Ok((receipt, text))
}

/// 控制器处缺的格子。`with_hall` 为真时连外面的配套厂房一起，设备已经搭好也行。
fn structure(st: &mut AuthorityState, at: [Coord; 3], with_hall: bool) -> Result<BuildPlan> {
    let blocks = st.physics_blocks()?;
    let factory = st.factory.as_ref();
    let gaps = factory.and_then(|f| f.structure_gaps(at));
    let around = factory.filter(|_| with_hall);
    let around = around.and_then(|f| f.structure_hall(at, &*blocks));
    if gaps.is_none() && around.is_none() {
        bail!("这里没有待搭建的控制器");
    }
    let mut plan = BuildPlan::new(gaps.unwrap_or_default());
    if let Some(around) = around {
        let mut natural = Registry::new();
        mw_worldgen::Palette::register(&mut natural).map_err(|e| anyhow!("{e}"))?;
        plan = plan.with_hall(
            around,
            |p| st.block_at([p.x, p.y, p.z]),
            &*blocks,
            |name| natural.lookup(name).is_some(),
        );
    }
    Ok(plan)
}

/// 厂房终端处照图纸 `print` 还缺的格子。
fn hall(st: &mut AuthorityState, at: [Coord; 3], print: u8, turn: u8) -> Result<BuildPlan> {
    let ground = st.crew_ground()?;
    let name = st.block_at(at).and_then(|b| st.catalog.block_table.name(b));
    let mut prints = hall_prints_of(name.unwrap_or_default());
    let print = prints.find(|(n, _)| *n == print).map(|(_, p)| p);
    let print = print.ok_or_else(|| anyhow!("这里没有能用这张图纸的厂房终端"))?;
    let at = BlockPos::new(at[0], at[1], at[2]);
    let look = |p: BlockPos| st.block_at([p.x, p.y, p.z]);
    let plan = print.plan(ground.blocks(), at, turn, look);
    let plan = plan.ok_or_else(|| anyhow!("图里有这个世界没有的方块"))?;
    if plan.blocked > 0 {
        bail!(
            "有 {} 格被挡住：先整平设备要占的地方，挪开箱子和机器",
            plan.blocked
        );
    }
    Ok(BuildPlan::new(plan.gaps()))
}

/// 整座都要归他编辑，方块也都要已经解锁，免得搭到一半停住。
fn may_build(st: &mut AuthorityState, player: PlayerId, plan: &BuildPlan) -> Result<()> {
    if plan.cells().is_empty() {
        bail!("已经没有缺的方块");
    }
    let own = |p: &BlockPos| st.grants.owns(player, chunk_of_block(&[p.x, p.y, p.z]));
    if !plan.cells().iter().all(|(p, _)| own(p)) {
        bail!("有一部分不归你编辑");
    }
    if creative(st, player) {
        return Ok(());
    }
    let kinds: BTreeSet<BlockId> = plan.cells().iter().map(|c| c.1).collect();
    for block in kinds.into_iter().filter(|b| *b != AIR) {
        let name = st.catalog.block_names.get(block.0 as usize);
        let item = name.and_then(|n| item_for_block(st.players.registry(), n));
        let item = item.ok_or_else(|| anyhow!("图里有不能放置的方块"))?;
        if let Some(why) = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, &item) {
            bail!("{why}");
        }
    }
    Ok(())
}

/// 手持的方块能不能当填方材料：只收地形和普通建材，未解锁的也不行。
fn material(st: &mut AuthorityState, player: PlayerId) -> Result<BlockId> {
    let ground = st.crew_ground()?;
    let core = st.players.core(player);
    let core = core.ok_or_else(|| anyhow!("还没进入世界"))?;
    let creative = core.mode == Mode::Creative;
    let held = core.active().held();
    let held = held.ok_or_else(|| anyhow!("填方要手持材料方块"))?;
    let item = st.players.registry().get(held.item).key.clone();
    let block = ground
        .material_of(&item)
        .ok_or_else(|| anyhow!("手上的东西不能当填方材料"))?;
    let locked = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, &item);
    if let Some(why) = locked.filter(|_| !creative) {
        bail!("{why}");
    }
    Ok(block)
}

/// 逐列找地面排任务。没加载、没有地面或地面不归他编辑的列跳过。
fn survey(
    st: &AuthorityState,
    player: PlayerId,
    depot: [Coord; 3],
    marks: &[(Area, Job)],
) -> Result<Vec<Task>> {
    let columns: i32 = marks.iter().map(|(a, _)| a.size()[0] * a.size()[1]).sum();
    if columns > MAX_COLUMNS {
        bail!("一次最多圈 {MAX_COLUMNS} 列");
    }
    let terrain = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .ok_or_else(|| anyhow!("地形不可用"))?
        .1;
    // 相邻的格子多半在同一个区块里，记住上一个省得反复查表。
    let mut last: Option<(ChunkPos, Option<&Chunk>)> = None;
    let mut owned: Option<(ChunkPos, bool)> = None;
    let mut tasks = Vec::new();
    for &(area, job) in marks {
        let top = survey_top(job, depot);
        tasks.extend(plan(area, job, |x, z| {
            let y = (top - coord(SURVEY_DEPTH)..=top).rev().find(|&y| {
                let at = BlockPos::new(x, y, z);
                let pos = at.chunk();
                let chunk = match last {
                    Some((p, chunk)) if p == pos => chunk,
                    _ => last.insert((pos, terrain.chunks.get(&pos))).1,
                };
                chunk.is_some_and(|c| st.catalog.block_table.is_solid(c.get(at.local())))
            })?;
            let pos = chunk_of_block(&[x, y, z]);
            let mine = match owned {
                Some((p, mine)) if p == pos => mine,
                _ => owned.insert((pos, st.grants.owns(player, pos))).1,
            };
            mine.then_some(y)
        }));
    }
    Ok(tasks)
}
