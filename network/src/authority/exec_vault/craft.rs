//! 库网终端的合成：按 3×3 摆放查配方，料从终端所在的网络（含外接箱子）扣，成品进背包。
//!
//! 配方与背包合成格是同一套。盘里那部分记成一次 [`VaultOp::Draw`]，和背包、箱子写进同一条
//! 交接日志。背包放不下全部时少做几份，一份也放不下就整条拒绝。

use super::super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_coord::Coord;
use mw_items::{Grid, ItemStack};
use mw_mod_containers::{supply_take, ContainersStage};
use mw_mod_player::{Op, PlayerStage};
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_vault_host::VaultOp;
use std::collections::BTreeMap;

/// 一次连续制作的上限。
const MAX_REPEAT: u32 = 64;

/// 背包差量、盘里做的操作、箱子差量。
pub(super) type Planned = (
    Option<PlayerStage>,
    Option<VaultOp>,
    Option<ContainersStage>,
);

/// 一种料：每份用几件、盘里有几件、外接箱子里有几件。
struct Need {
    key: String,
    each: u32,
    disks: u32,
    boxed: u64,
}

pub(super) fn plan(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    pattern: &[Option<String>; 9],
    all: bool,
) -> Result<Planned> {
    let reg = st.players.registry();
    let mut grid = Grid::new(3, 3);
    for (i, cell) in pattern.iter().enumerate() {
        if let Some(key) = cell {
            let id = reg.id(key).ok_or_else(|| anyhow!("没有这种物品"))?;
            grid.cells.set(i, Some(ItemStack::new(id, 1)));
        }
    }
    let recipe = grid
        .find(&st.players.recipes)
        .ok_or_else(|| anyhow!("这样摆做不出东西"))?;
    let output = recipe.output;
    let out_key = reg.get(output.item).key.clone();
    let mut needs: Vec<(String, u32, u32)> = Vec::new();
    for s in recipe.ingredients() {
        let item = reg.get(s.item);
        needs.push((item.key.clone(), s.item.0, s.count));
    }
    let host = st
        .dim
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    let (boxes, stock) = host.vault_external(pos, &mut st.dim.chests.containers);
    let needs: Vec<Need> = needs
        .into_iter()
        .map(|(key, id, each)| Need {
            disks: host
                .vault_disk_share(pos, &key, u32::MAX, true)
                .unwrap_or(0),
            boxed: stock.get(&id).copied().unwrap_or(0),
            key,
            each,
        })
        .collect();
    let stocked = needs
        .iter()
        .map(|n| (u64::from(n.disks) + n.boxed) / u64::from(n.each.max(1)))
        .min()
        .unwrap_or(0);
    let most = if all { MAX_REPEAT } else { 1 };
    let mut times = u32::try_from(stocked).unwrap_or(u32::MAX).min(most);
    if times == 0 {
        bail!("网络里的料不够");
    }
    let player_stage = loop {
        let give = Op::Give {
            key: ResKey {
                item: out_key.clone(),
                data: Vec::new(),
            },
            count: output.count * times,
        };
        match st.players.plan(player, give, None) {
            Ok(stage) => break stage,
            Err(_) if times > 1 => times -= 1,
            Err(err) => {
                let _ = st.online.chat.tell(player, "背包放不下".into());
                return Err(err);
            }
        }
    };
    let mut from_disks = Vec::new();
    let mut from_boxes = BTreeMap::new();
    for n in needs {
        let want = n.each * times;
        let share = want.min(n.disks);
        if share > 0 {
            from_disks.push((n.key.clone(), share));
        }
        if want > share {
            from_boxes.insert(n.key, want - share);
        }
    }
    let disks = (!from_disks.is_empty()).then_some(VaultOp::Draw { items: from_disks });
    let boxed = (!from_boxes.is_empty())
        .then(|| {
            supply_take(&st.chests.containers, &boxes, &from_boxes)
                .ok_or_else(|| anyhow!("外接的箱子里不够"))
        })
        .transpose()?;
    Ok((Some(player_stage), disks, boxed))
}
