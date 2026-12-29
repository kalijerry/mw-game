//! 工厂线与库网在方块/物品表里的静态装配计划；自 `registry_setup.rs` 拆出。

/// 工厂线（及库网）在注册表里的装配计划；两者都是静态清单，不做依赖解析。
#[cfg(feature = "factory")]
pub(crate) fn factory_plan(enable_factory: bool, enable_vault: bool) -> mw_runtime::PackPlan {
    // 终局与魔法随工厂开关一起装配：它们的分片物品与占位方块接在工业分片之后。
    const FACTORY: [&str; 8] = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "endgame",
        "magic",
        "blocks",
    ];
    let ordered = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| match m.id {
            "vault" => enable_vault,
            id => enable_factory && FACTORY.contains(&id),
        })
        .collect();
    mw_runtime::PackPlan { ordered }
}
