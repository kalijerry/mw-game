//! 玩法包物理声明接口：材质、方块材质绑定、方块物理属性与材质配对覆盖。
use mw_physics::{
    BlockPhysicsDef, MaterialDef, MaterialId, MaterialPairOverride, PhysicsError,
    PhysicsRegistryBuilder,
};

/// 玩法包声明的静态物理内容（材质定义、方块材质绑定、方块物理属性与配对覆盖）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackPhysics {
    /// 本包新增的物理材质 `(标识, 参数)`。
    pub materials: Vec<(MaterialId, MaterialDef)>,
    /// 本包方块到物理材质标识的映射 `(方块名, 材质标识)`。
    pub block_materials: Vec<(String, MaterialId)>,
    /// 本包方块到物理属性定义的映射 `(方块名, 密度/体积分数/阻力/水密性)`。
    pub block_physics: Vec<(String, BlockPhysicsDef)>,
    /// 本包声明的材质配对覆盖条目；来源包为空时自动填入所属包标识。
    pub pair_overrides: Vec<MaterialPairOverride>,
}

/// 将单个玩法包的物理声明写入装配器。
///
/// # Errors
///
/// 重复材质、非法值或冲突覆盖时返回 [`PhysicsError`]。
pub fn apply_pack_physics(
    builder: &mut PhysicsRegistryBuilder,
    source_pack: &str,
    decl: PackPhysics,
) -> Result<(), PhysicsError> {
    for (id, def) in decl.materials {
        builder.register_material(id, def, source_pack)?;
    }
    for (block, mat_id) in decl.block_materials {
        builder.register_block_material(block, mat_id, source_pack)?;
    }
    for (block, def) in decl.block_physics {
        builder.register_block_physics(block, def, source_pack)?;
    }
    for mut ov in decl.pair_overrides {
        if ov.source_pack.is_empty() {
            ov.source_pack = source_pack.to_owned();
        } else if ov.source_pack != source_pack {
            return Err(PhysicsError::InvalidValue(format!(
                "配对覆盖来源包 {:?} 与声明包 {:?} 不一致",
                ov.source_pack, source_pack
            )));
        }
        builder.register_pair_override(ov)?;
    }
    Ok(())
}
