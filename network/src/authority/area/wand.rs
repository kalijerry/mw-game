//! 换位、铺设棒头改哪些格、动哪些料。能搬的方块和核对规则与区域建造器同一份。

use super::site::{admit, Site};
use crate::authority::command::chunk_of_block;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_items::{Inventory, ItemId};
use mw_mod_player::Op;
use mw_packs::area::{AreaJob, AreaWorld};
use mw_runtime::ResKey;
use mw_session::PlayerId;
use mw_world::{BlockId, AIR};
use std::collections::VecDeque;

/// 一次最多改几格。
const MOST: usize = 9;
/// 快捷栏格数。
const HOTBAR: usize = 9;

/// 一次棒头动作要改的格和要动的料。
pub(in crate::authority) struct WandPlan {
    pub(in crate::authority) sets: Vec<([Coord; 3], BlockId)>,
    pub(in crate::authority) ops: Vec<Op>,
}

/// 铺设（`swap` 为假）或换位（为真）；没有可改的格返回 `None`。
/// 只改点中方块所在区块里的格：写权限按区块给，回执也只记一个区块。
pub(in crate::authority) fn plan(
    st: &AuthorityState,
    (player, recorded): (PlayerId, [f64; 3]),
    main: &Inventory,
    pos: [Coord; 3],
    swap: bool,
) -> Result<Option<WandPlan>> {
    // 还没上报过移动的人按记录里的落点算。
    let feet = st.player_feet(player).unwrap_or(recorded);
    let creative = st.creative(player);
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("地形不可用")?;
    let world = Site::new(st, terrain)?;
    let Some(block) = world.block(pos) else {
        return Ok(None);
    };
    let Some(item) = world.placeable(block) else {
        return Ok(None);
    };
    let fits = |cell: [Coord; 3], with: ItemId| {
        let job = AreaJob::Fill(with);
        chunk_of_block(&cell) == chunk_of_block(&pos)
            && admit(st, feet, [cell, cell], job, (player, creative)).is_ok()
    };
    let (used, cells, set) = if swap {
        let other = main.slots().iter().take(HOTBAR).flatten().find_map(|s| {
            let to = world.block_of(s.item)?;
            let plain = world.placeable(to) == Some(s.item);
            (to != block && plain).then_some((s.item, to))
        });
        let Some((used, to)) = other else {
            return Ok(None);
        };
        let most = MOST.min(main.count(used) as usize);
        let cells = connected(&world, pos, block, most, |c| fits(c, used));
        (used, cells, to)
    } else {
        let most = MOST.min(main.count(item) as usize);
        let [x, y, z] = pos;
        let cells = (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dz| [x + dx, y + 1, z + dz]))
            .filter(|&c| world.block(c) == Some(AIR) && fits(c, item))
            .take(most)
            .collect::<Vec<_>>();
        (item, cells, block)
    };
    if cells.is_empty() {
        return Ok(None);
    }
    let count = u32::try_from(cells.len()).context("count")?;
    let key = |id: ItemId| ResKey::plain(st.players.registry().get(id).key.clone());
    let mut ops = vec![Op::Take {
        key: key(used),
        count,
    }];
    if swap {
        ops.push(Op::Give {
            key: key(item),
            count,
        });
    }
    let sets = cells.into_iter().map(|c| (c, set)).collect();
    Ok(Some(WandPlan { sets, ops }))
}

/// 从 `start` 起、面相邻的同种方块，最多 `most` 格，近的在前。
fn connected(
    world: &Site<'_>,
    start: [Coord; 3],
    block: BlockId,
    most: usize,
    fits: impl Fn([Coord; 3]) -> bool,
) -> Vec<[Coord; 3]> {
    let mut found = Vec::new();
    let mut queue = VecDeque::from([start]);
    let mut seen = vec![start];
    while let Some(at) = queue.pop_front() {
        if found.len() >= most {
            break;
        }
        if !fits(at) {
            continue;
        }
        found.push(at);
        for axis in 0..3 {
            for step in [-1, 1] {
                let mut next = at;
                next[axis] += step;
                if !seen.contains(&next) && world.block(next) == Some(block) {
                    seen.push(next);
                    queue.push_back(next);
                }
            }
        }
    }
    found
}
