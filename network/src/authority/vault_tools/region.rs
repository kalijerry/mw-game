//! 区域封存盘的联机一侧：规则在 `mw-vault-host`，与单机同一份。
//! 方块改动和手上那张盘在同一次提交里落地。

use crate::authority::act_terrain::LocalTerrain;
use crate::authority::block_table::reference;
use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_mod_terrain::TerrainRead;
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_vault_host::{region_plan, region_tier, RegionDone, RegionError, SpatialError, REGION_PORT};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};

/// 最大的盘从封存口往外够到的格数。
const SPAN: i32 = 24;

/// 主手拿着封存盘点着封存口时接手；其余返回 `None`。
pub(super) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    let items = views.player.registry();
    let named = |id: mw_world::BlockId| st.catalog.block_names.get(id.0 as usize);
    let port = views.terrain.block(pos).and_then(named);
    if region_tier(&items.get(held.item).key).is_none() || port.is_none_or(|n| n != REGION_PORT) {
        return Ok(None);
    }
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| views.terrain.solid(p))
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let chunk_of = |p: [Coord; 3]| p.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let terrain = {
        let (_, snapshot) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let lo = pos.map(|v| v - coord(SPAN));
        let hi = pos.map(|v| v + coord(SPAN));
        LocalTerrain::gather(snapshot, &st.catalog.block_table, &st.chunk_revs, lo, hi)
    };
    let name_at = |p: BlockPos| {
        let id = terrain.block([p.x, p.y, p.z])?;
        Some((id != mw_world::AIR).then(|| named(id).cloned().unwrap_or_default()))
    };
    let port = BlockPos::new(pos[0], pos[1], pos[2]);
    let Some(plan) = region_plan(items, held, port, reference()?, &name_at) else {
        return Ok(None);
    };
    let [x, y, z] = chunk_of(pos);
    let chunk = ChunkPos::new(x, y, z);
    let plan = match plan {
        Ok(plan) => plan,
        Err(e) => {
            st.online.chat.tell(player, explain(&e))?;
            let (revision, t) = st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("terrain unavailable")?;
            return Ok(Some(Used::Quiet(CommandReceipt {
                chunk,
                revision,
                placements: t.placements,
            })));
        }
    };
    let mut stages = BaseStages::default();
    for (p, name) in &plan.edits {
        let cell = [p.x, p.y, p.z];
        if !st.claims_allow_edit(player, cell) {
            bail!("claim permission denied");
        }
        // 放回时本局方块表里没有的方块，和不认识的一样丢掉。
        if let Some(id) = terrain.block_id(name) {
            stages.terrain.set(cell, id);
        }
    }
    let key = |s: mw_items::ItemStack| {
        let data = s.data.and_then(|d| items.try_item_data(d));
        let data = data.map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        ResKey::new(items.get(s.item).key.clone(), data.unwrap_or_default())
    };
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::RewriteSlot {
            slot: u16::try_from(active.selected).context("slot")?,
            from: key(held),
            to: key(plan.disk),
        },
    };
    let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    stages.player = stage;
    st.online.chat.tell(player, done(&plan.done))?;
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

fn done(done: &RegionDone) -> String {
    match done {
        RegionDone::Sealed(n) => format!("已封存 {n} 个方块"),
        RegionDone::Unsealed { placed, skipped: 0 } => format!("已放回 {placed} 个方块"),
        RegionDone::Unsealed { skipped, .. } => format!("已放回，{skipped} 个缺失的方块丢掉了"),
    }
}

fn explain(e: &RegionError) -> String {
    let at = |p: &BlockPos| format!("({}, {}, {})", p.x, p.y, p.z);
    let (error, placing) = match e {
        RegionError::Corrupt(e) => return format!("盘里的封存内容读不出：{e}"),
        RegionError::Spatial { error, placing } => (error, *placing),
    };
    let what = if placing { "放回" } else { "封存" };
    match error {
        SpatialError::NoSuchTier => "这张盘的级别不能封存区域".into(),
        SpatialError::NotLoaded(p) => format!("{} 处还没加载，站近一点再试", at(p)),
        SpatialError::Empty => "区域里没有方块，没有可封存的内容".into(),
        SpatialError::Forbidden(p) => format!(
            "{} 处的方块不能封存（机器、设备、箱子、流体和基岩都不行）",
            at(p)
        ),
        SpatialError::Occupied(p) => format!("{what}失败：{} 处已被占用", at(p)),
    }
}
