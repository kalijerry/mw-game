//! 服务端的火焰认矿：规则在 `mw_sandbox::campfire`，与单机同一份。
//!
//! 变色按游戏时间推进；撒火的人走远、换维度，或写存档之前，篝火先变回平常的颜色。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{bulk::group, TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_player::PlayerRead;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::campfire::{
    is_campfire, survey_with, toss, Flame, Toss, CAMPFIRE, COLOR_MS, KEEP_REACH,
};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, ChunkPos, CHUNK_SIZE};
use mw_worldgen::dimension::DimensionId;
use std::collections::{BTreeMap, VecDeque};

/// 一堆正在变色的篝火。
pub(super) struct Burning {
    pub(super) dim: DimensionId,
    pub(super) at: [Coord; 3],
    pub(super) by: PlayerId,
    /// 当前颜色何时结束；0 表示第一种颜色还没点上。
    pub(super) until_ms: u64,
    pub(super) next: VecDeque<Flame>,
    /// 提示用哪一句：认出手里的矿，还是探到地下的矿。
    pub(super) soil: bool,
}

/// 全部正在变色、挂烤或有人坐着的露营状态。
#[derive(Default)]
pub(in crate::authority) struct Campfires {
    pub(super) color: Vec<Burning>,
    pub(super) cooking: BTreeMap<super::campfire_cook::CookKey, super::campfire_cook::CookingFire>,
    pub(in crate::authority) seated: BTreeMap<PlayerId, [Coord; 3]>,
}

fn note(flame: Flame, soil: bool) -> &'static str {
    match (flame.ore_item, soil) {
        ("copper_ore", false) => "火焰变绿了：这是铜",
        ("copper_ore", true) => "火焰变绿了：下面有铜",
        ("tin_ore", false) => "火焰变成蓝白色：这是锡",
        ("tin_ore", true) => "火焰变成蓝白色：下面有锡",
        ("zinc_ore", false) => "火焰变成青色：这是锌",
        ("zinc_ore", true) => "火焰变成青色：下面有锌",
        ("iron_ore", false) => "火里迸出金色火星：这是铁",
        ("iron_ore", true) => "火里迸出金色火星：下面有铁",
        (_, false) => "火焰变成银白色：这是镍",
        (_, true) => "火焰变成银白色：下面有镍",
    }
}

/// 手持矿石或散土点篝火时接手；不是这种情形返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let name = |b: BlockId| st.catalog.block_names.get(b.0 as usize).map(String::as_str);
    if !views
        .terrain
        .block(pos)
        .and_then(name)
        .is_some_and(is_campfire)
    {
        return super::campfire_cook::plan_cook_or_toggle(st, views, player, pos);
    }
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    let key = views.player.registry().get(held.item).key.clone();
    let Some(thrown) = toss(&key) else {
        return super::campfire_cook::plan_cook_or_toggle(st, views, player, pos);
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let soil = thrown == Toss::Soil;
    let queue: VecDeque<Flame> = match thrown {
        Toss::Ore(flame) => VecDeque::from([flame]),
        Toss::Soil => survey(st, pos)?.into(),
    };
    let mut stages = BaseStages::default();
    let spend = soil && !st.creative(player);
    if spend {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::TakeSlot {
                slot: u16::try_from(active.selected).context("slot")?,
                key: ResKey::plain(key),
                count: 1,
            },
        };
        let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
        stages.player = stage;
    }
    let dim = st.route.dims.current(player).dim;
    st.tools
        .campfires
        .color
        .retain(|b| b.dim != dim || b.at != pos);
    if queue.is_empty() {
        st.online
            .chat
            .tell(player, "火焰没有变色：这下面没有能认出来的矿".into())?;
    }
    // 队列为空时下一刻直接变回平常的颜色。
    st.tools.campfires.color.push(Burning {
        dim,
        at: pos,
        by: player,
        until_ms: 0,
        next: queue,
        soil,
    });
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(x, y, z);
    // 矿粉和创造模式什么都不消耗，只回个话。
    if !spend {
        let (revision, snap) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        return Ok(Some(Used::Quiet(CommandReceipt {
            chunk,
            revision,
            placements: snap.placements,
        })));
    }
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }))))
}

pub(in crate::authority) fn terrain(st: &AuthorityState) -> Result<&TerrainSnapshot> {
    let (_, snapshot) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(snapshot)
}

pub(in crate::authority) fn block_at(snap: &TerrainSnapshot, at: [Coord; 3]) -> Option<BlockId> {
    let chunk = at.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let local = at.map(|v| v.rem_euclid(coord(CHUNK_SIZE)) as u8);
    let chunk = snap
        .chunks
        .get(&ChunkPos::new(chunk[0], chunk[1], chunk[2]))?;
    Some(chunk.get(mw_world::LocalPos::new(local[0], local[1], local[2])))
}

fn survey(st: &AuthorityState, at: [Coord; 3]) -> Result<Vec<Flame>> {
    let snap = terrain(st)?;
    let id = |name: &str| st.catalog.block_names.iter().position(|n| n == name);
    Ok(survey_with(
        |f| {
            id(f.ore_block)
                .and_then(|i| u32::try_from(i).ok())
                .map(BlockId)
        },
        |p: BlockPos| block_at(snap, [p.x, p.y, p.z]),
        BlockPos::new(at[0], at[1], at[2]),
    ))
}

impl AuthorityState {
    /// 把 `at` 的篝火换成 `fire`；那里已经不是篝火返回假。
    fn recolor(&mut self, at: [Coord; 3], fire: &str) -> Result<bool> {
        let now =
            block_at(terrain(self)?, at).and_then(|b| self.catalog.block_names.get(b.0 as usize));
        if !now.is_some_and(|n| is_campfire(n)) {
            return Ok(false);
        }
        if now.is_some_and(|n| n == fire) {
            return Ok(true);
        }
        let id = self.catalog.block_names.iter().position(|n| n == fire);
        let id = BlockId(u32::try_from(id.context("campfire block")?)?);
        self.land_bulk(&group(&[(at, id)]))
    }

    /// `by` 还在这堆火旁边。
    fn tending(&self, by: PlayerId, dim: &DimensionId, at: [Coord; 3]) -> bool {
        if self.route.dims.current(by).dim != *dim {
            return false;
        }
        let snap = self.players.snap(by, self.player_feet(by));
        snap.core(by.0).is_some_and(|c| {
            let far: f64 = (0..3).map(|i| (c.pose.pos[i] - at[i] as f64).powi(2)).sum();
            far <= f64::from(KEEP_REACH).powi(2)
        })
    }

    /// 推进变色与挂烤的篝火：颜色到时换下一种，挂烤熟食到期弹出。
    pub(in crate::authority) fn step_campfires(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        for mut b in std::mem::take(&mut self.tools.campfires.color) {
            let near = self.tending(b.by, &b.dim, b.at);
            if near && now < b.until_ms {
                self.tools.campfires.color.push(b);
                continue;
            }
            let dim = b.dim.clone();
            let flame = b.next.pop_front().filter(|_| near);
            let fire = flame.map_or(CAMPFIRE, |f| f.fire);
            let lit = self.in_dim(&dim, |st| st.recolor(b.at, fire))??;
            if let Some(flame) = flame.filter(|_| lit) {
                self.online.chat.tell(b.by, note(flame, b.soil).into())?;
                b.until_ms = now + COLOR_MS;
                self.tools.campfires.color.push(b);
            }
        }
        self.step_campfire_cooking()
    }

    /// 全部篝火立刻变回平常的颜色。写存档前调用。
    pub(in crate::authority) fn settle_campfires(&mut self) -> Result<()> {
        for b in std::mem::take(&mut self.tools.campfires.color) {
            self.in_dim(&b.dim.clone(), |st| st.recolor(b.at, CAMPFIRE))??;
        }
        Ok(())
    }
}
