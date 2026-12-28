//! 便携存储盘的联机一侧：规则在 `mw-vault-host`。主背包和手上那张盘在同一次提交里改。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_mod_player::{Op, Plan, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_vault_host::{portable_contents, portable_remove, portable_store, PORTABLE_ITEM};
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 主手拿着便携存储盘右键时接手；其余返回 `None`。潜行是倒出来。
pub(super) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let items = views.player.registry();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    if items.get(held.item).key != PORTABLE_ITEM {
        return Ok(None);
    }
    let mut stage = PlayerStage::default();
    let mut apply = |op: Op| {
        let plan = Plan {
            player: player.0,
            op,
        };
        PlayerDomain::apply(views.player, &mut stage, &plan)
    };
    let crouching = st.player_pose(player).is_some_and(|p| p.crouching);
    let (disk, line) = if crouching {
        let mut gone = Vec::new();
        for (item, count) in portable_contents(items, held) {
            let key = ResKey::plain(items.get(item).key.clone());
            let mut left = u32::try_from(count).unwrap_or(u32::MAX);
            let mut chunk = left.min(u32::from(items.get(item).max_stack));
            let mut given = 0;
            // 整堆放不下就减半再试，直到一件也放不进。
            while chunk > 0 {
                let op = Op::Give {
                    key: key.clone(),
                    count: chunk,
                };
                match apply(op) {
                    Ok(()) => {
                        given += chunk;
                        left -= chunk;
                        chunk = chunk.min(left);
                    }
                    Err(_) => chunk /= 2,
                }
            }
            if given > 0 {
                gone.push((item, given));
            }
        }
        let total: u32 = gone.iter().map(|g| g.1).sum();
        if total == 0 {
            let why = match portable_contents(items, held).is_empty() {
                true => "便携存储盘是空的",
                false => "背包放不下了",
            };
            return tell(st, player, pos, why);
        }
        let disk = portable_remove(items, held, &gone).context("disk contents")?;
        (disk, format!("从便携存储盘取出 {total} 件"))
    } else {
        let offered = main_bag(items, active);
        let Some((disk, taken)) = portable_store(items, held, &offered) else {
            let why = match offered.is_empty() {
                true => "背包里没有可收的东西（快捷栏不收）",
                false => "便携存储盘装不下了",
            };
            return tell(st, player, pos, why);
        };
        for &(item, count) in &taken {
            let key = ResKey::plain(items.get(item).key.clone());
            apply(Op::Take { key, count }).map_err(|r| anyhow!("{r:?}"))?;
        }
        let total: u32 = taken.iter().map(|t| t.1).sum();
        (disk, format!("收进便携存储盘 {total} 件，潜行右键取出"))
    };
    apply(Op::RewriteSlot {
        slot: u16::try_from(active.selected).context("slot")?,
        from: key_of(items, held),
        to: key_of(items, disk),
    })
    .map_err(|r| anyhow!("{r:?}"))?;
    st.online.chat.tell(player, line)?;
    let mut stages = BaseStages::default();
    stages.player = stage;
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: ChunkPos::new(x, y, z),
    }))))
}

/// 主背包里快捷栏以外、不带附加数据也不带耐久的东西，按种类合计。
fn main_bag(items: &ItemRegistry, player: &mw_items::player::PlayerInv) -> Vec<(ItemId, u32)> {
    let mut out: Vec<(ItemId, u32)> = Vec::new();
    for slot in HOTBAR..player.inv.len() {
        let Some(stack) = player.inv.get(slot) else {
            continue;
        };
        if stack.data.is_some() || items.tool_durability(stack).is_some() {
            continue;
        }
        let count = u32::from(stack.count);
        match out.iter_mut().find(|o| o.0 == stack.item) {
            Some(o) => o.1 += count,
            None => out.push((stack.item, count)),
        }
    }
    out
}

fn key_of(items: &ItemRegistry, stack: ItemStack) -> ResKey {
    let data = stack.data.and_then(|d| items.try_item_data(d));
    let data = data.map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    ResKey::new(items.get(stack.item).key.clone(), data.unwrap_or_default())
}

/// 什么都没改时只告诉本人一句。
fn tell(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    line: &str,
) -> Result<Option<Used>> {
    st.online.chat.tell(player, line.to_owned())?;
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision,
        placements: t.placements,
    })))
}
