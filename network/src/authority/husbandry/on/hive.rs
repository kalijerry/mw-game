//! 右键野生蜂巢：与单机同一份物品规则（`mw_mod_husbandry::wild_bees`），蜂王和雄蜂直接入包，蜂巢消失。
use crate::authority::exec_act::Planned;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_mod_husbandry::wild_bees;
use mw_mod_player::Op;
use mw_runtime::action::{Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{BlockPos, Coord};

/// 收下 `pos` 处的野生蜂巢。背包放不下时整条操作被拒。
pub(super) fn plan_hive(
    views: &BaseViews<'_>,
    player: PlayerId,
    species: &str,
    pos: [Coord; 3],
    expect_rev: u64,
) -> Result<Planned> {
    // 蜂巢和花草一样挖得中但不挡路；前面的实心方块照样挡视线。
    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [Coord; 3]| {
        let blocks = if p == pos {
            views.terrain.selectable(p)
        } else {
            views.terrain.solid(p)
        };
        if blocks {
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
    let registry = views.player.registry();
    let ops = wild_bees(registry, species)
        .map_err(|e| anyhow!(e))?
        .into_iter()
        .map(|stack| {
            let data = stack
                .data
                .and_then(|d| registry.try_item_data(d))
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            Op::Give {
                key: ResKey::new(registry.get(stack.item).key.clone(), data),
                count: 1,
            }
        })
        .collect();
    let mut stages = BaseStages {
        player: super::plan::player_stage(views, player, ops)?,
        ..Default::default()
    };
    stages.terrain.set(pos, mw_world::AIR);
    Ok(Planned {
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
