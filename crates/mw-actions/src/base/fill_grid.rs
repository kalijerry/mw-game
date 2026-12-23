//! `Action::FillGrid` 多域编排：触达与锁权限门禁、容器取料规划与零增发守恒对冲。

use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::reach::check_reach;
use crate::table::CONTAINERS;
use crate::Part;
use mw_items::fill_plan::{plan_fill, FillError, FillMode, FillSnapshot};
use mw_mod_containers::fill_pull::{check_pulls, snapshot_containers, MAX_FILL_CONTAINERS};
use mw_mod_player::Op;
use mw_runtime::action::Reject;
use mw_world::Coord;

fn map_error(err: FillError) -> Reject {
    match err {
        FillError::UnsupportedRecipe => Reject::Invalid("非合成格配方或合成格尺寸无效"),
        FillError::NeedsWorkbench => Reject::Invalid("该配方需要工作台"),
        FillError::MissingIngredients { .. } => Reject::Invalid("配方原料不足"),
        FillError::InventoryFull { .. } => Reject::Invalid("背包已满，无法归还合成格物品"),
    }
}

/// 前置门禁：核对候选容器数上限、容器锁权限与玩家触达距离。
pub(crate) fn guard(
    views: &BaseViews<'_>,
    player: u64,
    containers: &[[Coord; 3]],
) -> Result<(), Reject> {
    if containers.len() > MAX_FILL_CONTAINERS {
        return Err(Reject::Invalid("候选容器过多"));
    }
    if containers.is_empty() {
        return Ok(());
    }
    let eye = views.eye(player).ok_or(Reject::Missing)?;
    let reach = views.reach(player);
    for &pos in containers {
        if views
            .containers
            .access(pos)
            .is_some_and(|a| !a.allows(player))
        {
            return Err(Reject::Invalid("容器已上锁"));
        }
        check_reach(eye, pos, reach)?;
    }
    Ok(())
}

/// 容器域检查：按确定性顺序读取候选容器，规划原子填料并生成容器侧负向守恒账。
pub(crate) fn check_containers(
    views: &BaseViews<'_>,
    player: u64,
    recipe_id: &str,
    dim: u8,
    mode: FillMode,
    containers: &[[Coord; 3]],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let core = views.player.core(player).ok_or(Reject::Missing)?;
    let origin = core.pose.pos.map(|v| v.floor() as Coord);
    let box_snaps = snapshot_containers(views.containers, origin, containers, player)?;
    let recipe = views
        .player
        .recipes()
        .get(recipe_id)
        .ok_or(Reject::Missing)?;
    let snap = FillSnapshot::from_player(core.active(), &box_snaps);
    let plan = plan_fill(views.player.registry(), &snap, recipe, dim, mode).map_err(map_error)?;
    let bundle = check_pulls(views.containers, &plan.pulls)?;
    plans.extra_containers = bundle.plans;
    plans.fill_incoming = bundle.incoming;
    Ok(Part {
        domain: CONTAINERS,
        reads: bundle.pins.clone(),
        writes: bundle.pins,
        ledger: bundle.ledger,
    })
}

/// 玩家域检查：以容器侧核对好的 `fill_incoming` 执行 `Op::FillGrid`，完成正向守恒对冲。
pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    recipe_id: &str,
    dim: u8,
    mode: FillMode,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let op = Op::FillGrid {
        recipe_id: recipe_id.to_owned(),
        dim,
        mode,
        incoming: plans.fill_incoming.clone(),
    };
    player_part(views, player, vec![(op, Book::Keep)], plans)
}
