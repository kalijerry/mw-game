//! 篝火直烤（最多 4 份、免燃料、烤熟自动弹出、拆毁弹出原料）、浇灭/复燃与信号炊烟高度。
//!
//! 可选存档域 `campfire_cook` 保存未烤完的挂位进度；旧存档缺省视为空。
//! 挂烤写入与熄火清色一律延迟至事务提交成功后执行（见 [`apply_effect`]），防止校验失败或
//! 回滚时产生免费挂烤食物或丢失变色状态。

pub(in crate::authority) use super::campfire_cook_save::{apply_effect, CampfireEffect};
use crate::authority::death_scatter::table_index;
use crate::authority::exec_act::Planned;
use crate::authority::exec_throw::spawn_line;
use crate::authority::fishing::Used;
use crate::authority::hand_use::campfire::{block_at, terrain};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_drops::DROPS_ID;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_runtime::RawCmd;
use mw_sandbox::campfire::{is_any_campfire, is_campfire, CAMPFIRE, CAMPFIRE_UNLIT};
use mw_sandbox::campfire_cook::{
    cook_output, smoke_height, toggle_action, CampfireCook, CampfireToggle, CAMPFIRE_COOK_SLOTS,
};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};
use mw_worldgen::dimension::DimensionId;

/// 正在挂烤的篝火条目。
#[derive(Clone, Debug)]
pub(super) struct CookingFire {
    pub(super) cook: CampfireCook,
    pub(super) last_ms: u64,
}

pub(super) type CookKey = (DimensionId, [Coord; 3]);

fn planned(stages: BaseStages, chunk: ChunkPos) -> Box<Planned> {
    Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    })
}

/// 接手篝火浇灭/复燃与免燃料直烤；不是这两种情形返回 `None`。
pub(in crate::authority) fn plan_cook_or_toggle(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let Some(block_name) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .map(String::as_str)
    else {
        return Ok(None);
    };
    if !is_any_campfire(block_name) {
        return Ok(None);
    }
    let is_lit = is_campfire(block_name);
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    let key = views.player.registry().get(held.item).key.clone();
    let eye = views.eye(player.0).context("player missing")?;
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(x, y, z);

    if let Some(toggle) = toggle_action(is_lit, &key) {
        check_aim(eye, pos, Sight::Block, &|p| {
            p == pos || views.terrain.solid(p)
        })
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
        let target = match toggle {
            CampfireToggle::Extinguish { .. } => CAMPFIRE_UNLIT,
            CampfireToggle::Relight => CAMPFIRE,
        };
        let target_id = views.terrain.block_id(target).context("campfire block")?;
        let mut stages = BaseStages::default();
        stages.terrain.set(pos, target_id);
        if matches!(toggle, CampfireToggle::Extinguish { wear_tool: true }) && !st.creative(player)
        {
            let intent = Intent {
                player: player.0,
                expect_rev: None,
                op: Op::WearHeld { amount: 1 },
            };
            let checked =
                PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
            let mut stage = PlayerStage::default();
            PlayerDomain::apply(views.player, &mut stage, &checked.plan)
                .map_err(|r| anyhow!("{r:?}"))?;
            stages.player = stage;
        }
        let dim = st.route.dims.current(player).dim;
        return match toggle {
            CampfireToggle::Extinguish { .. } => Ok(Some(Used::Campfire(
                planned(stages, chunk),
                CampfireEffect::Extinguish { dim, pos },
            ))),
            CampfireToggle::Relight => Ok(Some(Used::Commit(planned(stages, chunk)))),
        };
    }

    if !is_lit || cook_output(&key).is_none() {
        return Ok(None);
    }
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let dim = st.route.dims.current(player).dim;
    let now_ms = st.world.now_ms();
    let count = st
        .tools
        .campfires
        .cooking
        .get(&(dim.clone(), pos))
        .map_or(0, |e| e.cook.len());
    if count >= CAMPFIRE_COOK_SLOTS {
        st.online
            .chat
            .tell(player, "篝火上的 4 个烤位已满".into())?;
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
    let effect = CampfireEffect::PushCook {
        dim,
        pos,
        key: key.clone(),
        now_ms,
    };
    if !st.creative(player) {
        let mut stages = BaseStages::default();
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
        return Ok(Some(Used::Campfire(planned(stages, chunk), effect)));
    }
    apply_effect(st, effect);
    let (revision, snap) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk,
        revision,
        placements: snap.placements,
    })))
}

impl AuthorityState {
    /// 按篝火下方方块返回炊烟高度（格）；不是篝火返回 `None`。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn campfire_smoke_height(&self, pos: [Coord; 3]) -> Option<u32> {
        let snap = terrain(self).ok()?;
        let name = block_at(snap, pos).and_then(|b| self.catalog.block_names.get(b.0 as usize))?;
        if !is_campfire(name) {
            return None;
        }
        let below = [pos[0], pos[1].saturating_sub(1), pos[2]];
        let below_name = block_at(snap, below)
            .and_then(|b| self.catalog.block_names.get(b.0 as usize))
            .map_or("base:air", String::as_str);
        Some(smoke_height(below_name))
    }

    /// 推进所有挂烤篝火；烤熟或篝火被拆时弹出物品掉落。单处出错不丢弃其他篝火挂烤记录。
    pub(in crate::authority) fn step_campfire_cooking(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let entries = std::mem::take(&mut self.tools.campfires.cooking);
        let mut first_err: Option<anyhow::Error> = None;
        for ((dim, pos), mut entry) in entries {
            let dt = now.saturating_sub(entry.last_ms);
            let res = self.in_dim(&dim, |st| {
                let name = block_at(terrain(st)?, pos)
                    .and_then(|b| st.catalog.block_names.get(b.0 as usize))
                    .map(String::as_str);
                let (popped, keep) = match name {
                    Some(n) if is_campfire(n) => (entry.cook.advance(dt), true),
                    Some(n) if is_any_campfire(n) => (Vec::new(), true),
                    _ => (entry.cook.take_all(), false),
                };
                if !popped.is_empty() {
                    spawn_popped(st, pos, &popped)?;
                }
                Ok::<_, anyhow::Error>(keep)
            });
            match res.and_then(|inner| inner) {
                Ok(keep) => {
                    entry.last_ms = now;
                    if keep && !entry.cook.is_empty() {
                        self.tools.campfires.cooking.insert((dim, pos), entry);
                    }
                }
                Err(e) => {
                    self.tools.campfires.cooking.insert((dim, pos), entry);
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }
        first_err.map_or(Ok(()), Err)
    }
}

pub(super) fn spawn_popped(
    st: &mut AuthorityState,
    pos: [Coord; 3],
    items: &[String],
) -> Result<()> {
    let mut lines = Vec::new();
    for key in items {
        let Some(item_idx) = table_index(st, &ResKey::plain(key.clone())) else {
            continue;
        };
        let at = [
            pos[0] as f64 + 0.5,
            pos[1] as f64 + 0.9,
            pos[2] as f64 + 0.5,
        ];
        lines.push(spawn_line(
            st,
            None,
            (at, [0.0, 2.2, 0.0]),
            (item_idx, 1, 200),
        ));
    }
    if lines.is_empty() {
        return Ok(());
    }
    let rev = st.world.revision(DROPS_ID).unwrap_or(0);
    let _ = st.world.submit(RawCmd {
        target: DROPS_ID.into(),
        player: 0,
        op: 0,
        expected_revision: rev,
        payload: lines.join("\n").into_bytes(),
    });
    Ok(())
}
