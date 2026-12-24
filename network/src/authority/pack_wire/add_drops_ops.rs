//! 从 `pack_wire` 拆出：`add_drops`、`add_drops_with_field`。

use super::*;

/// 统一用真实地形与附着空间解析器装配掉落物域；
/// 无论是否安装玩法包，物理步长、重力场、碰撞面和摩擦算法完全一致。
#[cfg(test)]
pub(in super::super) fn add_drops(
    set: &mut mw_runtime::ModuleSet,
    plan: Option<&PackPlan>,
    names: &mw_world::NameTable,
    legacy: Option<Vec<u8>>,
) {
    let fixed = plan.is_some_and(|p| p.contains("machine") && p.contains("logistics"))
        && names
            .names()
            .iter()
            .any(|n| n == mw_factory_host::VACUUM_BLOCK);
    set.add(mw_mod_drops::HostDrops::new(fixed, legacy));
}

/// 同 [`add_drops`]，并接入实时真实地形场与附着空间解析器（禁止空世界回退到默认平面）。
pub(in super::super) fn add_drops_with_field(
    set: &mut mw_runtime::ModuleSet,
    plan: Option<&PackPlan>,
    names: &mw_world::NameTable,
    legacy: Option<Vec<u8>>,
    field: Arc<dyn mw_mod_drops::Field + Send + Sync>,
    resolver: Arc<dyn mw_mod_drops::SpaceResolver>,
    sim_gate: mw_mod_drops::SimGate,
) {
    let fixed = plan.is_some_and(|p| p.contains("machine") && p.contains("logistics"))
        && names
            .names()
            .iter()
            .any(|n| n == mw_factory_host::VACUUM_BLOCK);
    set.add(
        mw_mod_drops::HostDrops::new(fixed, legacy)
            .with_field(field)
            .with_space_resolver(resolver)
            .with_sim_gate(sim_gate),
    );
}
