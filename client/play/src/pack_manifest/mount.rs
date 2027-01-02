//! 在注册前校验挂载标识，并将运行期实例按清单计划排列。

use super::resolve_pack_plan;
use crate::pack::PackConfig;
use mw_runtime::{PackPlan, PackRequirements, ENGINE_VERSION};
use std::collections::BTreeSet;

/// 运行期标识可能与清单标识不同，无清单的扩展同样不能重复挂载。
pub(super) fn check_mount_ids(cfg: &PackConfig) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    #[cfg(feature = "farm")]
    if cfg.enable_farm {
        ids.insert(crate::packs::FARM_PACK_ID);
    }
    #[cfg(feature = "husbandry")]
    if cfg.enable_husbandry {
        ids.insert(crate::packs::HUSBANDRY_PACK_ID);
    }
    #[cfg(feature = "combat")]
    if cfg.enable_combat {
        ids.insert(crate::packs::COMBAT_PACK_ID);
        ids.insert(crate::packs::ECONOMY_PACK_ID);
    }
    for pack in &cfg.packs {
        if !ids.insert(pack.id()) {
            return Err(format!("玩法包重复挂载：{}", pack.id()));
        }
    }
    Ok(())
}

/// 开关对应的清单只声明一次，校验通过后才追加实际实例。
pub(crate) fn prepare_pack_config(
    mut cfg: PackConfig,
) -> Result<(PackConfig, PackPlan, PackRequirements), String> {
    cfg.enable_factory &= cfg!(feature = "factory");
    cfg.enable_vault &= cfg!(feature = "vault");
    cfg.enable_farm &= cfg!(feature = "farm");
    cfg.enable_husbandry &= cfg!(feature = "husbandry");
    cfg.enable_combat &= cfg!(feature = "combat");
    cfg.enable_naval &= cfg!(feature = "naval");
    let plan = resolve_pack_plan(&cfg)?;
    let enabled = cfg.enabled_ids();
    crate::packs::append_builtin_packs(&mut cfg.packs, &enabled);
    cfg.packs.sort_by_cached_key(|pack| {
        pack.manifest()
            .and_then(|m| plan.ordered.iter().position(|p| p.id == m.id))
            .unwrap_or(usize::MAX)
    });
    let requirements = PackRequirements::from_plan(ENGINE_VERSION, &plan);
    Ok((cfg, plan, requirements))
}

impl crate::game::VoxelGame {}
