//! `Action::ChainCraft` 多域编排：容器触达与锁权限门禁、权威空间预检与 `Burn/Mint` 账本事务。

use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::reach::check_reach;
use crate::table::CONTAINERS;
use crate::Part;
use mw_items::bom::BomRules;
use mw_items::craft_plan::{simulate_chain_spec, ChainCraftSpec, PreflightError};
use mw_items::fill_plan::FillSnapshot;
use mw_mod_containers::fill_pull::{check_pulls, snapshot_containers};
use mw_mod_player::Op;
use mw_runtime::action::Reject;
use mw_world::Coord;

fn map_error(err: PreflightError) -> Reject {
    match err {
        PreflightError::EmptyPlan => Reject::Invalid("连锁合成步骤为空"),
        PreflightError::UnknownRecipe { .. } => Reject::Invalid("连锁合成配方无效"),
        PreflightError::TooManySteps { .. } => Reject::Invalid("连锁合成步数超过上限"),
        PreflightError::TooManyRuns { .. } => Reject::Invalid("连锁合成总次数超过上限"),
        PreflightError::TooManyContainers { .. } => Reject::Invalid("候选容器过多"),
        PreflightError::NeedsWorkbench { .. } => Reject::Invalid("该配方需要工作台"),
        PreflightError::UnsupportedStation { .. } => Reject::Invalid("不支持的合成工位"),
        PreflightError::MissingMaterial { .. } => Reject::Invalid("连锁合成原料不足"),
        PreflightError::MissingCatalyst { .. } => Reject::Invalid("缺少连锁合成催化剂"),
        PreflightError::InsufficientDurability { .. } => Reject::Invalid("工具耐久不足"),
        PreflightError::InsufficientSpace { .. } => Reject::Invalid("背包空位不足"),
    }
}

/// 前置门禁：核对协议步数/容器上限、容器锁权限与玩家触达距离。
pub(crate) fn guard(
    views: &BaseViews<'_>,
    player: u64,
    spec: &ChainCraftSpec,
) -> Result<(), Reject> {
    spec.validate_bounds().map_err(map_error)?;
    if spec.containers.is_empty() {
        return Ok(());
    }
    let eye = views.eye(player).ok_or(Reject::Missing)?;
    let reach = views.reach(player);
    for &pos in &spec.containers {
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

/// 容器域检查：按确定性顺序读取候选容器，权威重跑 `SpacePreflight` 并生成容器侧负向守恒账。
pub(crate) fn check_containers(
    views: &BaseViews<'_>,
    player: u64,
    spec: &ChainCraftSpec,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let core = views.player.core(player).ok_or(Reject::Missing)?;
    let origin = core.pose.pos.map(|v| v.floor() as Coord);
    let box_snaps = snapshot_containers(views.containers, origin, &spec.containers, player)?;
    let snap = FillSnapshot::from_player(core.active(), &box_snaps);
    let sim = simulate_chain_spec(
        views.player.registry(),
        views.player.recipes(),
        &snap,
        spec,
        &BomRules::default(),
    )
    .map_err(map_error)?;
    let bundle = check_pulls(views.containers, &sim.container_pulls)?;
    plans.extra_containers = bundle.plans;
    plans.fill_incoming = bundle.incoming;
    Ok(Part {
        domain: CONTAINERS,
        reads: bundle.pins.clone(),
        writes: bundle.pins,
        ledger: bundle.ledger,
    })
}

/// 玩家域检查：以容器侧核对好的 `fill_incoming` 执行 `Op::ChainCraft`，完成守恒对冲与 `Burn/Mint`。
pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    spec: &ChainCraftSpec,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let op = Op::ChainCraft {
        spec: spec.clone(),
        incoming: plans.fill_incoming.clone(),
    };
    player_part(views, player, vec![(op, Book::Keep)], plans)
}
