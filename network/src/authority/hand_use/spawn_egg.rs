//! 服务端的生物召唤卵右键裁决：直接复用 `/summon` 的权限校验与生成路径。
//!
//! 规则：
//! - 权限与 `/summon` 一致，须持有 [`CommandPerm::Creative`]；无权限拒绝且不扣物品；
//! - 对着地面或方块侧面右键时，放在命中面的相邻空格（实心格不放、不扣）；
//! - 对着水面（或水内）右键时，仅水生/两栖/水禽生物放进水里；陆地生物拒绝且不扣；
//! - 创造模式不消耗，生存模式每成功放出一只扣除一枚召唤卵。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::grants::CommandPerm;
use crate::authority::recovery::{Refusal, RefuseRule};
use crate::authority::srv_cmd::summon::{self, SummonCmd, SummonCoord};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::face_neighbor;
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_packs::spawn_eggs::{is_aquatic, kind_for_item};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

fn is_water_block(name: Option<&str>) -> bool {
    name.is_some_and(|n| n.starts_with("base:water"))
}

fn quiet_receipt(st: &AuthorityState, chunk: ChunkPos) -> Result<Used> {
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Used::Quiet(CommandReceipt {
        chunk,
        revision,
        placements: t.placements,
    }))
}

fn pick_spawn_pos(
    views: &BaseViews<'_>,
    name_at: impl Fn([Coord; 3]) -> Option<String>,
    kind: &str,
    pos: [Coord; 3],
    face: u8,
) -> Result<Option<[f64; 3]>> {
    let clicked_water = is_water_block(name_at(pos).as_deref());
    let cell = if clicked_water {
        if !is_aquatic(kind) {
            return Ok(None);
        }
        pos
    } else {
        let next = face_neighbor(pos, face).context("bad face")?;
        if is_water_block(name_at(next).as_deref()) && !is_aquatic(kind) {
            return Ok(None);
        }
        if views.terrain.solid(next) {
            return Ok(None);
        }
        next
    };
    Ok(Some([
        cell[0] as f64 + 0.5,
        cell[1] as f64,
        cell[2] as f64 + 0.5,
    ]))
}

/// 主手手持生物召唤卵右键时接手；手持其他物品返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    (pos, face): ([Coord; 3], u8),
    expect_rev: u64,
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    let held_key = views.player.registry().get(held.item).key.clone();
    let Some(kind) = kind_for_item(&held_key) else {
        return Ok(None);
    };
    let hosting = st.grants.is_host(player) && st.creative(player);
    if !hosting && !st.grants.has_command(player, CommandPerm::Creative) {
        bail!(Refusal::of(RefuseRule::NoAccess));
    }
    let name_at = |p: [Coord; 3]| {
        let id = views.terrain.block(p)?;
        st.catalog.block_names.get(id.0 as usize).cloned()
    };
    let clicked_water = is_water_block(name_at(pos).as_deref());
    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [Coord; 3]| {
        if (clicked_water && p == pos) || views.terrain.solid(p) {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(x, y, z);
    if expect_rev != 0 && views.terrain.chunk_rev([x, y, z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    summon::check_allowed(st, &kind)?;
    let Some(spawn_pos) = pick_spawn_pos(views, name_at, &kind, pos, face)? else {
        st.online.chat.tell(player, "此处不能放置该生物".into())?;
        return quiet_receipt(st, chunk).map(Some);
    };
    // 生存模式先校验扣除一枚召唤卵的可行性，确保召唤失败时不误扣。
    let consume_stage = if st.creative(player) {
        None
    } else {
        let slot = u16::try_from(active.selected).context("slot")?;
        let data = held
            .data
            .and_then(|d| views.player.registry().try_item_data(d))
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::TakeSlot {
                slot,
                key: ResKey::new(held_key, data),
                count: 1,
            },
        };
        let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
        Some(stage)
    };
    let cmd = SummonCmd {
        kind,
        pos: Some(spawn_pos.map(SummonCoord::Abs)),
        residency: None,
    };
    summon::run(st, player, &cmd)?;
    let Some(player_stage) = consume_stage else {
        return quiet_receipt(st, chunk).map(Some);
    };
    let stages = BaseStages {
        player: player_stage,
        ..BaseStages::default()
    };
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
