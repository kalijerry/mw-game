//! 掉落物专属默认材质与标准地面配对弹性覆盖。
//!
//! 保持 `PLAIN_MATERIAL.restitution = 0.0` 不动，仅对 `"base:drop"` 与标准地表材质配对
//! 提供自然轻弹系数；冰面摩擦不低于 `base:ice` 及默认配对值（与冰道物流严格隔离）。

use crate::registry::PhysicsRegistryBuilder;
use crate::{canonical_pair, MaterialDef, MaterialId, MaterialPairOverride};

/// 掉落物默认材质稳定标识。
pub const DROP_MATERIAL_ID: &str = "base:drop";

/// 掉落物默认材质参数（与普通固体摩擦一致，默认带轻微弹性）。
pub const DROP_MATERIAL: MaterialDef = MaterialDef {
    static_friction: 0.90,
    kinetic_friction: 0.75,
    restitution: 0.25,
};

/// 掉落物与标准地表的配对覆盖表：`(地表材质标识, 有效配对参数)`。
///
/// 冰面配对摩擦取不低于默认公式 `sqrt(0.90 * 0.12) ≈ 0.3286` / `sqrt(0.75 * 0.09) ≈ 0.2598`
/// 的数值，避免顺带调低冰面摩擦。
const DROP_PAIR_OVERRIDES: &[(&str, MaterialDef)] = &[
    (
        "base:plain",
        MaterialDef {
            static_friction: 0.90,
            kinetic_friction: 0.75,
            restitution: 0.25,
        },
    ),
    (
        "base:sand",
        MaterialDef {
            static_friction: 1.30,
            kinetic_friction: 1.20,
            restitution: 0.10,
        },
    ),
    (
        "base:mud",
        MaterialDef {
            static_friction: 1.60,
            kinetic_friction: 1.50,
            restitution: 0.04,
        },
    ),
    (
        "base:snow",
        MaterialDef {
            static_friction: 1.00,
            kinetic_friction: 0.90,
            restitution: 0.08,
        },
    ),
    (
        "base:ice",
        MaterialDef {
            static_friction: 0.33,
            kinetic_friction: 0.26,
            restitution: 0.35,
        },
    ),
];

/// 返回规范化后的掉落物与标准地表默认配对覆盖列表。
#[must_use]
pub fn default_drop_pair_overrides() -> Vec<MaterialPairOverride> {
    let drop_id = MaterialId(DROP_MATERIAL_ID.to_owned());
    DROP_PAIR_OVERRIDES
        .iter()
        .map(|&(surface, effective)| MaterialPairOverride {
            pair: canonical_pair(drop_id.clone(), MaterialId(surface.to_owned())),
            effective,
            source_pack: "base".to_owned(),
        })
        .collect()
}

/// 向物理注册表装配器写入 `"base:drop"` 材质与标准地面弹性配对覆盖。
pub(crate) fn register_drop_defaults(builder: &mut PhysicsRegistryBuilder) {
    let _ = builder.register_material(
        MaterialId(DROP_MATERIAL_ID.to_owned()),
        DROP_MATERIAL,
        "base",
    );
    for entry in default_drop_pair_overrides() {
        let _ = builder.register_pair_override(entry);
    }
}
