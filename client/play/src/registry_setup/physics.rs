//! 按装配计划与额外玩法包生成冻结物理注册表。

use crate::pack::GameplayPack;

/// 按装配计划生成单机与独服共用的冻结物理注册表（底座默认材质 + 计划内包声明）。
pub fn physics_registry(
    plan: &mw_runtime::PackPlan,
) -> Result<mw_physics::PhysicsRegistry, String> {
    mw_packs::builtin()
        .build_physics_registry(plan)
        .map_err(|e| e.to_string())
}

/// 按装配计划与额外挂载的 [`GameplayPack`] 生成冻结物理注册表。
pub fn build_physics_with(
    plan: &mw_runtime::PackPlan,
    packs: &[Box<dyn GameplayPack>],
) -> Result<mw_physics::PhysicsRegistry, String> {
    let mut builder = mw_physics::PhysicsRegistryBuilder::with_defaults();
    let builtin = mw_packs::builtin();
    for manifest in &plan.ordered {
        let deps = manifest.deps.iter().map(|d| d.id.to_owned());
        builder.with_pack_deps(manifest.id, deps);
        if let Some(entry) = builtin.get(manifest.id) {
            mw_packs::apply_pack_physics(&mut builder, manifest.id, entry.content.physics())
                .map_err(|e| e.to_string())?;
        }
    }
    for pack in packs {
        let source_pack = if let Some(manifest) = pack.manifest() {
            let deps = manifest.deps.iter().map(|d| d.id.to_owned());
            builder.with_pack_deps(manifest.id, deps);
            if builtin.get(manifest.id).is_some() && plan.contains(manifest.id) {
                continue;
            }
            manifest.id
        } else {
            pack.id()
        };
        mw_packs::apply_pack_physics(&mut builder, source_pack, pack.physics())
            .map_err(|e| e.to_string())?;
    }
    builder.freeze().map_err(|e| e.to_string())
}
