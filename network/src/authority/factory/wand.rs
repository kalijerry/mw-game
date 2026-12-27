//! 服务端的谐导棒右键：充谐、装棒头、修补、催长。算哪几格换成什么在 `mw_sandbox::wand`，与单机同一份。

use super::FactoryHost;
use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_items::Inventory;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::wand::{self, Edit, Focus};
use mw_session::PlayerId;
use mw_world::{BlockId, ChunkPos, CHUNK_SIZE};

mod light;
mod spread;

/// 把一格的改动翻成玩家意图。改动只会换掉原物品、改数量或拿走一件。
fn op(views: &BaseViews<'_>, main: &Inventory, edit: Edit) -> Result<Op> {
    let reg = views.player.registry();
    let key = |s: mw_items::ItemStack| {
        let data = s.data.map(|d| (*reg.item_data(d)).clone());
        ResKey::new(
            reg.get(s.item).key.clone(),
            data.unwrap_or_default().into_iter().collect(),
        )
    };
    let old = main.get(edit.slot).context("slot is empty")?;
    let slot = u16::try_from(edit.slot).context("slot")?;
    Ok(match edit.stack {
        Some(new) if new.item != old.item || new.data != old.data => Op::SwapOne {
            slot,
            from: key(old),
            to: key(new),
        },
        rest => Op::TakeSlot {
            slot,
            key: key(old),
            count: old.count - rest.map_or(0, |s| s.count),
        },
    })
}

fn stage(views: &BaseViews<'_>, player: PlayerId, ops: Vec<Op>) -> Result<PlayerStage> {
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

/// 手持催长棒头且存量够、点的是作物时，扣谐的那一步。
#[cfg(feature = "farm")]
pub(in crate::authority) fn grow_op(
    views: &BaseViews<'_>,
    player: PlayerId,
    block: &str,
) -> Result<Option<Op>> {
    if mw_mod_farm::host::crop_stage_of(block).is_none() {
        return Ok(None);
    }
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let reg = views.player.registry();
    wand::spend(reg, &active.inv, active.selected, Focus::Grow)
        .map(|edit| op(views, &active.inv, edit))
        .transpose()
}

/// 手持谐导棒或棒头点充谐台，或手持修补棒头的棒点方块时接手；其余返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let reg = views.player.registry();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    if !wand::is_wand_item(&reg.get(held.item).key) {
        return Ok(None);
    }
    let at_charger = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize))
        .is_some_and(|n| n == mw_packs::CHARGER_BLOCK);
    let main = &active.inv;
    let mut taken = None;
    let gathered = (!at_charger)
        .then(|| gather(st, views, main, active.selected, pos))
        .flatten();
    if let Some(lit) = (!at_charger)
        .then(|| light::light(st, views, player, main, active.selected, pos))
        .transpose()?
        .flatten()
    {
        return Ok(Some(lit));
    }
    if let Some(done) = (!at_charger)
        .then(|| spread::spread(st, views, player, main, active.selected, pos))
        .transpose()?
        .flatten()
    {
        return Ok(Some(done));
    }
    let edits: Vec<Edit> = if let Some(edit) = gathered {
        vec![edit]
    } else if !at_charger {
        match wand::mend(reg, main, active.selected) {
            Some(edits) => edits.to_vec(),
            None => return Ok(None),
        }
    } else if let Some(edits) = wand::install(reg, main, active.selected) {
        edits.to_vec()
    } else {
        let stock = st.factory.as_ref().and_then(|f| f.charger_stock(pos));
        match stock.and_then(|s| wand::charge(reg, main, active.selected, s)) {
            Some((edit, n)) => {
                taken = Some(n);
                vec![edit]
            }
            None => Vec::new(),
        }
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    if edits.is_empty() {
        st.chat
            .tell(player, "台上没有能收的谐质，或没有可装棒头的棒。".into())?;
        return quiet(st, pos).map(Some);
    }
    // 创造模式装棒头不扣手里的棒头。
    let creative = core.mode == Mode::Creative;
    let holding_wand = wand::wand(reg, held).is_some();
    let ops = edits
        .into_iter()
        .filter(|e| !(creative && !holding_wand && e.slot == active.selected))
        .map(|e| op(views, main, e))
        .collect::<Result<Vec<_>>>()?;
    let player_stage = stage(views, player, ops)?;
    if let Some(n) = taken {
        st.factory
            .as_mut()
            .context("factory unavailable")?
            .take_charge(pos, n)
            .map_err(|e| anyhow!(e))?;
    }
    Ok(Some(commit(player_stage, pos)))
}

fn chunk_of(pos: [Coord; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    ChunkPos::new(x, y, z)
}

/// 只改背包的一次提交。
fn commit(player: PlayerStage, pos: [Coord; 3]) -> Used {
    Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages: BaseStages {
                player,
                ..BaseStages::default()
            },
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: chunk_of(pos),
    }))
}

/// 换掉背包里一格。
pub(super) fn commit_edit(
    views: &BaseViews<'_>,
    player: PlayerId,
    main: &Inventory,
    edit: Edit,
    pos: [Coord; 3],
) -> Result<Used> {
    let ops = vec![op(views, main, edit)?];
    Ok(commit(stage(views, player, ops)?, pos))
}

/// 接手了这次右键，但没有要提交的改动。
pub(super) fn quiet(st: &mut AuthorityState, pos: [Coord; 3]) -> Result<Used> {
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Used::Quiet(CommandReceipt {
        chunk: chunk_of(pos),
        revision,
        placements: t.placements,
    }))
}

/// 手持搬运棒头点装着东西的箱子：排一次吸取，返回扣过谐的那格。
fn gather(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    main: &Inventory,
    slot: usize,
    pos: [Coord; 3],
) -> Option<Edit> {
    let reg = views.player.registry();
    let edit = wand::spend(reg, main, slot, Focus::Gather)?;
    let names: Vec<String> = st
        .chests
        .lookup(pos)
        .0?
        .keyed()
        .into_iter()
        .flatten()
        .map(|(key, _)| key.item)
        .collect();
    if names.is_empty() {
        return None;
    }
    let host = st.factory.as_mut()?;
    host.state.vacuum.burst(pos, wand::GATHER_RANGE, names);
    Some(edit)
}

impl FactoryHost {
    /// `pos` 处的机械臂能不能用预设卡、选着什么配方。
    pub(in crate::authority) fn arm_card(
        &self,
        pos: [Coord; 3],
    ) -> Option<(bool, Option<&'static str>)> {
        mw_packs::arm_card(self.state.sites.as_ref()?.sim(), pos)
    }

    /// `pos` 处节点上装着的实物件，加上贴着的面件（`cover_<种类>`）。
    pub(in crate::authority) fn installed_modules(&self, pos: [Coord; 3]) -> Vec<String> {
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        self.state.industry.mounted_parts(at)
    }

    /// 站点上可记任务的累计数。`what` 是按下的按钮，或放进去的物品。
    pub(in crate::authority) fn quest_tally(
        &self,
        pos: [Coord; 3],
        what: Result<&str, &str>,
    ) -> Option<(String, u64)> {
        let sim = self.state.sites.as_ref()?.sim();
        match what {
            Ok(button) => mw_packs::quests::press_tally(sim, pos, button),
            Err(item) => mw_packs::quests::hand_tally(sim, pos, item),
        }
    }

    /// `pos` 处充谐台上的四种基谐；那里不是充谐台为 `None`。
    pub(in crate::authority) fn charger_stock(&self, pos: [Coord; 3]) -> Option<[u32; 4]> {
        mw_packs::charger_stock(self.state.sites.as_ref()?.sim(), pos)
    }

    /// 从 `pos` 处的充谐台上取走这些量。
    pub(in crate::authority) fn take_charge(
        &mut self,
        pos: [Coord; 3],
        taken: [u32; 4],
    ) -> Result<(), String> {
        let sites = self.state.sites.as_mut().ok_or("站点宿主未装配")?;
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        let [a, b, c, d] = taken;
        sites
            .command(
                mw_packs::CHARGER_ID,
                "take",
                at,
                &format!("{a} {b} {c} {d}"),
            )
            .map(drop)
    }
}

#[cfg(test)]
mod tests;
