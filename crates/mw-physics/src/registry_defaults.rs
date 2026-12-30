//! 底座默认物理材质参数与标准方块绑定，保证空装配计划普通世界开局可用。
use crate::armor::ArmorMaterialDef;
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
    (
        "base:pack_ice",
        MaterialDef {
            static_friction: 0.04,
            kinetic_friction: 0.02,
            restitution: 0.0,
        },
    ),
    (
        "base:blue_ice",
        MaterialDef {
            static_friction: 0.008,
            kinetic_friction: 0.004,
            restitution: 0.0,
        },
    ),
];

const DEFAULT_BLOCK_BINDINGS: &[(&str, &str)] = &[
    ("base:ice", "base:ice"),
    ("base:pack_ice", "base:pack_ice"),
    ("base:blue_ice", "base:blue_ice"),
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

const DEFAULT_ARMOR_MATERIALS: &[(&str, ArmorMaterialDef)] = &[
    (
        "base:planks",
        ArmorMaterialDef {
            along_stiffness_scale: 0.40,
            across_stiffness_scale: 0.05,
            along_toughness_scale: 0.25,
            across_toughness_scale: 0.05,
            yield_threshold: 0.20,
            seam_efficiency: 0.45,
            ricochet_cos_threshold: 0.15,
            ricochet_restitution: 0.10,
            spall_factor: 0.15,
            max_plastic_dent: 0.18,
            hardening_slope: 0.05,
        },
    ),
    ("base:iron_block", ArmorMaterialDef::baseline_steel()),
    (
        "base:iron_hull_riveted",
        ArmorMaterialDef {
            along_stiffness_scale: 0.9,
            across_stiffness_scale: 0.30,
            along_toughness_scale: 0.85,
            across_toughness_scale: 0.42,
            yield_threshold: 0.8,
            seam_efficiency: 0.55,
            ricochet_cos_threshold: 0.26,
            ricochet_restitution: 0.35,
            spall_factor: 0.2,
            max_plastic_dent: 0.32,
            hardening_slope: 0.2,
        },
    ),
    (
        "base:iron_hull_welded",
        ArmorMaterialDef {
            along_stiffness_scale: 0.9,
            across_stiffness_scale: 0.30,
            along_toughness_scale: 0.85,
            across_toughness_scale: 0.42,
            yield_threshold: 0.8,
            seam_efficiency: 0.82,
            ricochet_cos_threshold: 0.26,
            ricochet_restitution: 0.35,
            spall_factor: 0.2,
            max_plastic_dent: 0.32,
            hardening_slope: 0.2,
        },
    ),
    (
        "base:steel_hull_riveted",
        ArmorMaterialDef {
            along_stiffness_scale: 1.2,
            across_stiffness_scale: 0.40,
            along_toughness_scale: 1.35,
            across_toughness_scale: 0.68,
            yield_threshold: 1.4,
            seam_efficiency: 0.68,
            ricochet_cos_threshold: 0.26,
            ricochet_restitution: 0.35,
            spall_factor: 0.2,
            max_plastic_dent: 0.24,
            hardening_slope: 0.2,
        },
    ),
    (
        "base:steel_hull_welded",
        ArmorMaterialDef {
            along_stiffness_scale: 1.2,
            across_stiffness_scale: 0.40,
            along_toughness_scale: 1.35,
            across_toughness_scale: 0.68,
            yield_threshold: 1.4,
            seam_efficiency: 0.92,
            ricochet_cos_threshold: 0.26,
            ricochet_restitution: 0.35,
            spall_factor: 0.2,
            max_plastic_dent: 0.24,
            hardening_slope: 0.2,
        },
    ),
    (
        "base:alloy_skin",
        ArmorMaterialDef {
            along_stiffness_scale: 0.90,
            across_stiffness_scale: 0.15,
            along_toughness_scale: 0.85,
            across_toughness_scale: 0.35,
            yield_threshold: 0.75,
            seam_efficiency: 0.75,
            ricochet_cos_threshold: 0.24,
            ricochet_restitution: 0.30,
            spall_factor: 0.12,
            max_plastic_dent: 0.35,
            hardening_slope: 0.15,
        },
    ),
    (
        "base:rolled_armor",
        ArmorMaterialDef {
            along_stiffness_scale: 1.40,
            across_stiffness_scale: 0.70,
            along_toughness_scale: 1.65,
            across_toughness_scale: 1.05,
            yield_threshold: 1.80,
            seam_efficiency: 0.90,
            ricochet_cos_threshold: 0.34,
            ricochet_restitution: 0.55,
            spall_factor: 0.40,
            max_plastic_dent: 0.20,
            hardening_slope: 0.35,
        },
    ),
    (
        "base:cross_ply",
        ArmorMaterialDef {
            along_stiffness_scale: 1.20,
            across_stiffness_scale: 1.00,
            along_toughness_scale: 1.90,
            across_toughness_scale: 1.55,
            yield_threshold: 1.50,
            seam_efficiency: 0.94,
            ricochet_cos_threshold: 0.30,
            ricochet_restitution: 0.45,
            spall_factor: 0.08,
            max_plastic_dent: 0.15,
            hardening_slope: 0.45,
        },
    ),
];

/// 向装配器写入底座默认材质、方块绑定、方块物理属性、装甲材料预设和标准地面配对覆盖。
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
    for &(id, def) in DEFAULT_ARMOR_MATERIALS {
        let _ = builder.register_armor_material(MaterialId(id.to_owned()), def, "base");
    }
    let player = MaterialId("base:player".to_owned());
    for &(id, def) in DEFAULT_MATERIALS[1..5]
        .iter()
        .chain(DEFAULT_MATERIALS[6..8].iter())
    {
        let _ = builder.register_pair_override(MaterialPairOverride {
            pair: (player.clone(), MaterialId(id.to_owned())),
            effective: def,
            source_pack: "base".to_owned(),
        });
    }
    crate::registry_drop_defaults::register_drop_defaults(builder);
}

/// 底座自带的装甲材料；没有装配物理注册表的宿主按这张表查。
#[must_use]
pub fn default_armor_material(id: &str) -> Option<ArmorMaterialDef> {
    let found = DEFAULT_ARMOR_MATERIALS.iter().find(|(n, _)| *n == id);
    found.map(|(_, def)| *def)
}
