//! 区域封存盘在世界里的用法：手持盘右键区域封存口，空盘封存、满盘放回。
//!
//! 区域是封存口正上方的立方体，水平居中、底面紧贴封存口上沿，边长由盘的级别定。
//! 封存的内容放在物品附加数据的 [`REGION_ENTRY`] 键下，整体成败，见 `mw-vault-site::spatial`。

use crate::survival::Survival;
use mw_vault_host::{
    region_apply, region_plan, RegionDone, RegionError, SpatialError, REGION_PORT,
};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, AIR};

/// 封存内容在物品附加数据里的键名。
pub use mw_vault_host::REGION_ENTRY;

fn explain(e: &SpatialError, placing: bool) -> String {
    let at = |p: BlockPos| format!("({}, {}, {})", p.x, p.y, p.z);
    match e {
        SpatialError::NoSuchTier => crate::i18n::tr("play.vault.region.bad_tier"),
        SpatialError::NotLoaded(p) => {
            let pos = at(*p);
            crate::i18n::tr_args("play.vault.region.unloaded", &[("pos", &pos)])
        }
        SpatialError::Empty => crate::i18n::tr("play.vault.region.empty"),
        SpatialError::Forbidden(p) => {
            let pos = at(*p);
            crate::i18n::tr_args("play.vault.region.forbidden", &[("pos", &pos)])
        }
        SpatialError::Occupied(p) => {
            let what = crate::i18n::tr(if placing {
                "play.vault.region.op_place"
            } else {
                "play.vault.region.op_seal"
            });
            let pos = at(*p);
            crate::i18n::tr_args(
                "play.vault.region.occupied",
                &[("what", &what), ("pos", &pos)],
            )
        }
    }
}

/// 手持区域封存盘右键 `port`。返回要给玩家的提示，不相干时返回 `None`。
pub(crate) fn region_use(
    world: &mut World,
    reg: &dyn BlockRegistry,
    s: &mut Survival<'_>,
    port: BlockPos,
) -> Option<String> {
    if reg.def(world.block(port)?)?.name != REGION_PORT {
        return None;
    }
    let held = s.inv.held()?;
    let plan = region_plan(s.items, held, port, reg, &|p| {
        let id = world.block(p)?;
        Some((id != AIR).then(|| reg.def(id).map(|d| d.name.clone()).unwrap_or_default()))
    })?;
    let plan = match plan {
        Ok(plan) => plan,
        Err(RegionError::Spatial { error, placing }) => return Some(explain(&error, placing)),
        Err(RegionError::Corrupt(error)) => {
            return Some(crate::i18n::tr_args(
                "play.vault.region.corrupt",
                &[("error", &error)],
            ));
        }
    };
    region_apply(world, reg, &plan.edits);
    let slot = s.inv.selected;
    s.inv.inv.set(slot, Some(plan.disk));
    let (key, n) = match plan.done {
        RegionDone::Sealed(n) => ("play.vault.region.sealed", n),
        RegionDone::Unsealed { placed, skipped: 0 } => ("play.vault.region.unsealed", placed),
        RegionDone::Unsealed { skipped, .. } => ("play.vault.region.unsealed_skipped", skipped),
    };
    Some(crate::i18n::tr_args(key, &[("count", &n.to_string())]))
}
