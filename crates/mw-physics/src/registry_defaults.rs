//! 底座默认物理材质参数与标准方块绑定，保证空装配计划普通世界开局可用。
use crate::registry::PhysicsRegistryBuilder;
use crate::{BlockPhysicsDef, MaterialDef, MaterialFamily, MaterialId, MaterialPairOverride};

/// 普通默认地面与玩家鞋底的基础材质参数（对齐 `mw-player` 既有默认值）。
pub(crate) const PLAIN_MATERIAL: MaterialDef = MaterialDef {
    static_friction: 0.90,
    kinetic_friction: 0.75,
    restitution: 0.0,
};

const DEFAULT_MATERIALS: &[(&str, MaterialDef)] = &[
    ("base:plain", PLAIN_MATERIAL),
    (
        "base:ice",
        MaterialDef {
            static_friction: 0.12,
            kinetic_friction: 0.09,
            restitution: 0.0,
        },
    ),
    (
        "base:sand",
        MaterialDef {
            static_friction: 1.30,
            kinetic_friction: 1.20,
            restitution: 0.0,
        },
    ),
    (
        "base:mud",
        MaterialDef {
            static_friction: 1.60,
            kinetic_friction: 1.50,
            restitution: 0.0,
        },
    ),
    (
        "base:snow",
        MaterialDef {
            static_friction: 1.00,
            kinetic_friction: 0.90,
            restitution: 0.0,
        },
    ),
    ("base:player", PLAIN_MATERIAL),
];

const DEFAULT_BLOCK_BINDINGS: &[(&str, &str)] = &[
    ("base:ice", "base:ice"),
    ("base:pack_ice", "base:ice"),
    ("base:blue_ice", "base:ice"),
    ("base:sand", "base:sand"),
    ("base:red_sand", "base:sand"),
    ("base:gravel", "base:sand"),
    ("base:clay", "base:mud"),
    ("base:silt", "base:mud"),
    ("base:snow", "base:snow"),
];

const DEFAULT_BLOCK_PHYSICS: &[(&str, BlockPhysicsDef)] = &[
    ("base:air", BlockPhysicsDef::for_family(MaterialFamily::Air)),
    (
        "base:water",
        BlockPhysicsDef::for_family(MaterialFamily::Fluid),
    ),
    (
        "base:vehicle_envelope",
        BlockPhysicsDef::for_family(MaterialFamily::Cloth),
    ),
    (
        "base:wool",
        BlockPhysicsDef::for_family(MaterialFamily::Cloth),
    ),
    (
        "base:planks",
        BlockPhysicsDef::for_family(MaterialFamily::Wood),
    ),
    (
        "base:log",
        BlockPhysicsDef::for_family(MaterialFamily::Wood),
    ),
    (
        "base:glass",
        BlockPhysicsDef::for_family(MaterialFamily::Glass),
    ),
    (
        "base:stone",
        BlockPhysicsDef::for_family(MaterialFamily::Stone),
    ),
    (
        "base:cobblestone",
        BlockPhysicsDef::for_family(MaterialFamily::Stone),
    ),
    (
        "base:iron_block",
        BlockPhysicsDef::for_family(MaterialFamily::Metal),
    ),
    (
        "base:copper_block",
        BlockPhysicsDef::for_family(MaterialFamily::HeavyMetal),
    ),
    (
        "base:lead_block",
        BlockPhysicsDef::for_family(MaterialFamily::Ballast),
    ),
];

/// 向装配器写入底座默认材质、方块绑定、方块物理属性和标准地面配对覆盖。
pub(crate) fn register_defaults(builder: &mut PhysicsRegistryBuilder) {
    for &(id, def) in DEFAULT_MATERIALS {
        let _ = builder.register_material(MaterialId(id.to_owned()), def, "base");
    }
    for &(block, mat) in DEFAULT_BLOCK_BINDINGS {
        let _ = builder.register_block_material(block, MaterialId(mat.to_owned()), "base");
    }
    for &(block, def) in DEFAULT_BLOCK_PHYSICS {
        let _ = builder.register_block_physics(block, def, "base");
    }
    let player = MaterialId("base:player".to_owned());
    for &(id, def) in &DEFAULT_MATERIALS[1..5] {
        let _ = builder.register_pair_override(MaterialPairOverride {
            pair: (player.clone(), MaterialId(id.to_owned())),
            effective: def,
            source_pack: "base".to_owned(),
        });
    }
}
