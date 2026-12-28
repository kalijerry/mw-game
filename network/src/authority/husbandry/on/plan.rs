//! 经现有 `Use` 与 `Break` 命令的畜牧钩子：喂饲料、繁殖、取产出，以及拆除后的状态同步。
//! 钩子在核对阶段只改宿主的草稿，提交成功后才由 [`settle`] 换入，失败则丢弃。

use super::world::PlanPasture;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_mod_husbandry::host::{TroughUse, FEED_MIX_ITEM, FODDER_ITEM, TROUGH_BLOCK};
use mw_mod_husbandry::wild_hive_species;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, Coord};

/// 命令开始前清掉上一次遗留的草稿。
pub(in crate::authority) fn begin(st: &mut AuthorityState) {
    if let Some(pens) = st.husbandry.as_mut() {
        pens.pending = None;
        pens.signal = None;
    }
}

/// 拆除命令的目标：提交后目标格已是空气，所以提交前先记下是什么。
pub(in crate::authority) struct Broken {
    pos: [Coord; 3],
}

/// 拆除命令指向饲槽时记下目标。
pub(in crate::authority) fn peek_break(
    st: &AuthorityState,
    cmd: &AuthorityCommand,
) -> Option<Broken> {
    st.husbandry.as_ref()?;
    let AuthorityCommand::Break { pos, .. } = *cmd else {
        return None;
    };
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let chunk = snap.chunks.get(&at.chunk())?;
    let name = st
        .catalog
        .block_names
        .get(chunk.get(at.local()).0 as usize)?;
    (name == TROUGH_BLOCK).then_some(Broken { pos })
}

pub(super) fn player_stage(
    views: &BaseViews<'_>,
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
        let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(stage)
}

/// 主手点饲槽（喂饲料、开始繁殖或取走产出）或野生蜂巢（收蜂）。其余交互返回 `None`，交给基础规则。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
    now: u64,
) -> Result<Option<Planned>> {
    if st.husbandry.is_none() {
        return Ok(None);
    }
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize));
    if let Some(species) = name.and_then(|n| wild_hive_species(n)) {
        return super::hive::plan_hive(views, player, species, pos, expect_rev).map(Some);
    }
    if name.is_none_or(|name| name != TROUGH_BLOCK) {
        return Ok(None);
    }
    let core = views.player.core(player.0).context("player missing")?;
    let held = core
        .active()
        .held()
        .map(|s| views.player.registry().get(s.item).key.as_str());
    let feed = held.filter(|k| [FODDER_ITEM, FEED_MIX_ITEM].contains(k));
    let feed = feed.map(str::to_owned);
    let creative = core.mode == Mode::Creative;
    // 与基础规则同样的触达与视线核对：目标是被作用的实心方块。
    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [Coord; 3]| {
        if views.terrain.solid(p) {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let chunk = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    if expect_rev != 0 && views.terrain.chunk_rev([chunk.x, chunk.y, chunk.z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    let pens = st.dim.husbandry.as_mut().context("husbandry")?;
    let mut draft = pens.host.clone();
    let (_, snap) = st
        .dim
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    let mut world = PlanPasture {
        terrain: snap,
        wanted_spawn: false,
        land: pens.land.clone(),
    };
    let mut stages = BaseStages::default();
    let key = |name: &str| ResKey::plain(name.to_owned());
    // 主手是饲料就扣一份放进去；创造模式不扣。扣不了按没有饲料处理，转去繁殖或取产出。
    let ops = if creative {
        Vec::new()
    } else {
        vec![Op::Take {
            key: key(feed.as_deref().unwrap_or(FODDER_ITEM)),
            count: 1,
        }]
    };
    let fed = feed.is_some()
        && player_stage(views, player, ops)
            .map(|stage| stages.player = stage)
            .is_ok();
    let mut changes_player = fed && !creative;
    let used = if fed && feed.as_deref() == Some(FEED_MIX_ITEM) {
        draft.feed_mixed(pos, now, &mut world);
        TroughUse::Fed
    } else if fed {
        draft.feed(pos, now, &mut world)
    } else {
        draft.use_idle(pos, now)
    };
    match used {
        TroughUse::Took(items) => {
            pens.signal = Some("husbandry:collect");
            let ops = items
                .into_iter()
                .map(|(item, count)| Op::Give {
                    key: key(&item),
                    count,
                })
                .collect();
            stages.player = player_stage(views, player, ops)?;
            changes_player = true;
        }
        TroughUse::Idle => bail!("trough has nothing to do"),
        TroughUse::Bred => pens.signal = Some("husbandry:bred"),
        TroughUse::Fed => {}
    }
    if world.wanted_spawn {
        bail!("pasture is mid-birth, retry next tick");
    }
    if !changes_player {
        // 没有背包变化的操作也要有一次世界写入：原地重写饲槽。
        stages.terrain.set(pos, BlockId(pens.trough));
    }
    pens.pending = Some(draft);
    Ok(Some(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }))
}

/// 命令提交成功后：换入草稿，并把拆除同步给宿主。
pub(in crate::authority) fn settle(
    st: &mut AuthorityState,
    player: PlayerId,
    broken: Option<Broken>,
) {
    let Some(pens) = st.husbandry.as_mut() else {
        return;
    };
    let signal = pens.signal.take();
    if let Some(draft) = pens.pending.take() {
        pens.host = draft;
    }
    if let Some(Broken { pos }) = broken {
        // 畜栏里没取走的产出随之丢弃；绑定的生物编号留在生物宿主，不再归属任何畜栏。
        let _ = pens.host.break_trough(pos);
    }
    if let Some(key) = signal {
        crate::authority::quest::watch::signal(st, player, key, 1);
    }
}
