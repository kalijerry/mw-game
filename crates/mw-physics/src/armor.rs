//! 载具各向异性装甲材料描述符与校验/仲裁辅助。
//!
//! 承接总览 #3547 §6：
//! - 本模块仅定义纯数据静态材料参数，不存放逐格动态损伤状态，也不介入静态地形/建筑。
//! - 所有数值校验仅使用 IEEE-754 基础浮点比较，不含平台差异超越函数。
//! - 默认分级预设为概念参考值，待后续压测与实机平衡校准。
use crate::{MaterialId, PhysicsError};
use std::collections::BTreeMap;

/// 塑性凹陷上限相对于单格尺寸的最大允许比例（硬截断 `w_max <= 0.45 * cell_size`）。
pub const MAX_PLASTIC_DENT_RATIO: f32 = 0.45;

/// 单种载具各向异性装甲材料的纯数据静态描述符。
///
/// 以基准低碳钢板的归一化倍率为参考；实际弯曲刚度与屈曲承载力由下游规则包结合板厚与
/// 跨距计算。所有字段须为有限数且落在物理有效区间内。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorMaterialDef {
    /// 沿条主轴 `u` 的刚度倍率（须 `> 0`）。
    pub along_stiffness_scale: f32,
    /// 跨条横轴 `v` 的刚度倍率（须 `> 0`）。
    pub across_stiffness_scale: f32,
    /// 沿条方向的断裂韧性倍率（须 `> 0`）。
    pub along_toughness_scale: f32,
    /// 跨条方向的断裂韧性倍率（须 `> 0`）。
    pub across_toughness_scale: f32,
    /// 等效屈服阈值 `F_y`（须 `> 0`）。
    pub yield_threshold: f32,
    /// 接缝效率 `eta`，须位于 `(0.0, 1.0]`。
    pub seam_efficiency: f32,
    /// 跳弹临界角余弦阈值 `|n · dir| <= threshold`，须位于 `[0.0, 1.0]`。
    ///
    /// 直接存储点积余弦值，避免运行期调用三角函数。
    pub ricochet_cos_threshold: f32,
    /// 跳弹恢复系数，须位于 `[0.0, 1.0]`。
    pub ricochet_restitution: f32,
    /// 背面层裂因子（须 `>= 0`；`0.0` 表示无层裂）。
    pub spall_factor: f32,
    /// 塑性凹陷上限（相对于格尺寸的比例，须位于 `[0.0, MAX_PLASTIC_DENT_RATIO]`）。
    pub max_plastic_dent: f32,
    /// 各向同性硬化斜率 `H`（须 `>= 0`；`0.0` 表示理想弹塑性）。
    pub hardening_slope: f32,
}

impl ArmorMaterialDef {
    /// 基准低碳钢板参考参数（待实机校准）。
    #[must_use]
    pub const fn baseline_steel() -> Self {
        Self {
            along_stiffness_scale: 1.00,
            across_stiffness_scale: 0.33,
            along_toughness_scale: 1.00,
            across_toughness_scale: 0.45,
            yield_threshold: 1.00,
            seam_efficiency: 0.65,
            ricochet_cos_threshold: 0.26,
            ricochet_restitution: 0.35,
            spall_factor: 0.25,
            max_plastic_dent: 0.30,
            hardening_slope: 0.20,
        }
    }

    /// 校验全部数值字段的有限性、符号与取值范围。
    ///
    /// # Errors
    ///
    /// 任意字段为 `NaN`、无穷大、负值、非正倍率/屈服阈值、接缝效率不在 `(0.0, 1.0]`，
    /// 或跳弹/凹陷比例越界时返回 [`PhysicsError::InvalidValue`]。
    pub fn validate(&self) -> Result<(), PhysicsError> {
        check_positive(self.along_stiffness_scale, "沿条刚度倍率")?;
        check_positive(self.across_stiffness_scale, "跨条刚度倍率")?;
        check_positive(self.along_toughness_scale, "沿条断裂韧性倍率")?;
        check_positive(self.across_toughness_scale, "跨条断裂韧性倍率")?;
        check_positive(self.yield_threshold, "等效屈服阈值")?;
        if !self.seam_efficiency.is_finite()
            || self.seam_efficiency <= 0.0
            || self.seam_efficiency > 1.0
        {
            return Err(PhysicsError::InvalidValue(
                "接缝效率必须为 (0, 1] 内的有限数".into(),
            ));
        }
        check_unit_range(self.ricochet_cos_threshold, "跳弹临界角余弦")?;
        check_unit_range(self.ricochet_restitution, "跳弹恢复系数")?;
        check_non_negative(self.spall_factor, "层裂因子")?;
        if !self.max_plastic_dent.is_finite()
            || !(0.0..=MAX_PLASTIC_DENT_RATIO).contains(&self.max_plastic_dent)
        {
            return Err(PhysicsError::InvalidValue(format!(
                "塑性凹陷上限必须为 [0, {MAX_PLASTIC_DENT_RATIO}] 内的有限数"
            )));
        }
        check_non_negative(self.hardening_slope, "硬化斜率")?;
        Ok(())
    }
}

/// 在注册表冻结阶段校验并仲裁待生效的装甲材料描述符。
///
/// 若同一 `MaterialId` 被多个包声明，仅当后声明包显式依赖前声明包时允许覆盖。
pub(crate) fn arbitrate_armor_materials(
    pending: &[(MaterialId, ArmorMaterialDef, String)],
    depends_on: impl Fn(&str, &str) -> bool,
) -> Result<BTreeMap<MaterialId, ArmorMaterialDef>, PhysicsError> {
    let mut active: BTreeMap<MaterialId, (ArmorMaterialDef, String)> = BTreeMap::new();
    for (id, def, pack) in pending {
        def.validate()?;
        if let Some((_, prev_pack)) = active.get(id) {
            if !depends_on(pack, prev_pack) {
                return Err(PhysicsError::ConflictingPairOverride {
                    a: id.0.clone(),
                    b: "armor_material".to_owned(),
                    first: prev_pack.clone(),
                    second: pack.clone(),
                });
            }
        }
        active.insert(id.clone(), (*def, pack.clone()));
    }
    Ok(active.into_iter().map(|(k, (v, _))| (k, v)).collect())
}

fn check_positive(value: f32, label: &str) -> Result<(), PhysicsError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(PhysicsError::InvalidValue(format!("{label}必须为正有限数")));
    }
    Ok(())
}

fn check_non_negative(value: f32, label: &str) -> Result<(), PhysicsError> {
    if !value.is_finite() || value < 0.0 {
        return Err(PhysicsError::InvalidValue(format!(
            "{label}必须为有限非负数"
        )));
    }
    Ok(())
}

fn check_unit_range(value: f32, label: &str) -> Result<(), PhysicsError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(PhysicsError::InvalidValue(format!(
            "{label}必须为 [0, 1] 内的有限数"
        )));
    }
    Ok(())
}
