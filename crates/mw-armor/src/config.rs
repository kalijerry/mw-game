//! 载具各向异性装甲可调预算上限、LOD 阈值与物理调参。
//!
//! 本模块中所有默认值均为待后续 `4096` 格齐射基准（S08）与实机体验校准的初始参考值，
//! 不得在求解器内部硬编码为不可配置常量。
use crate::types::ArmorError;
use mw_physics::MAX_PLASTIC_DENT_RATIO;

/// 默认单格尺寸（单位：格）。
pub const DEFAULT_CELL_SIZE: f32 = 1.0;

/// 单个模块化动态载具默认最大格数上限。
pub const MAX_VEHICLE_CELLS: usize = 131_072;

/// 性能预算、并发队列上限与远距 LOD 可调配置。
///
/// 默认值为初始估计值，待 S08 基准压测后按实测 CPU/内存数据标定。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorBudgetConfig {
    /// 单辆载具允许编译的最大格数上限。
    pub max_vehicle_cells: usize,
    /// 单次命中局部冲量扩散的最大 BFS 跳数。
    pub max_propagation_hops: u32,
    /// 单次命中局部扩散最多访问的拓扑边数。
    pub max_visited_edges: usize,
    /// 每辆载具每固定物理步允许断开的最大接缝边数（超额顺延）。
    pub max_seams_severed_per_step: usize,
    /// 单次拆分事件允许产出的独立碎块刚体上限。
    pub max_fragment_bodies: usize,
    /// 启用全精度局部求解与细粒度凹陷法线的近距阈值（格）。
    pub lod_full_distance: f32,
    /// 切换粗粒度衰减求解的远距阈值（格，须 `>= lod_full_distance`）。
    pub lod_coarse_distance: f32,
    /// 编解码允许接受的最大稀疏条目数（防畸形包内存放大）。
    pub max_codec_entries: usize,
}

impl Default for ArmorBudgetConfig {
    fn default() -> Self {
        Self {
            max_vehicle_cells: MAX_VEHICLE_CELLS,
            max_propagation_hops: 8,
            max_visited_edges: 128,
            max_seams_severed_per_step: 16,
            max_fragment_bodies: 16,
            lod_full_distance: 64.0,
            lod_coarse_distance: 160.0,
            max_codec_entries: 16_384,
        }
    }
}

impl ArmorBudgetConfig {
    /// 校验预算配置字段的有效性。
    ///
    /// # Errors
    ///
    /// 若格数上限/条目标限为 `0` 或 LOD 距离非有限/倒置，则返回 [`ArmorError::InvalidInput`]。
    pub fn validate(&self) -> Result<(), ArmorError> {
        if self.max_vehicle_cells == 0 {
            return Err(ArmorError::InvalidInput(
                "max_vehicle_cells 必须大于 0".into(),
            ));
        }
        if self.max_codec_entries == 0 {
            return Err(ArmorError::InvalidInput(
                "max_codec_entries 必须大于 0".into(),
            ));
        }
        if !self.lod_full_distance.is_finite()
            || !self.lod_coarse_distance.is_finite()
            || self.lod_full_distance < 0.0
            || self.lod_coarse_distance < self.lod_full_distance
        {
            return Err(ArmorError::InvalidInput(
                "LOD 距离必须为有限非负数且 lod_coarse_distance >= lod_full_distance".into(),
            ));
        }
        Ok(())
    }
}

/// 装甲力学响应与量化的示例调参（待实机校准）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorTuning {
    /// 冲量换算等效瞬态力时的最小接触持续时间下限（秒）。
    pub min_contact_duration_s: f32,
    /// 冲量换算等效瞬态力时的最大接触持续时间上限（秒）。
    pub max_contact_duration_s: f32,
    /// 触发载具碰撞体局部外廓更新的凹陷比例阈值（相对单格尺寸）。
    pub dent_collision_threshold_ratio: f32,
    /// 塑性凹陷硬上限比例（相对单格尺寸，不得超过 [`MAX_PLASTIC_DENT_RATIO`]）。
    pub max_plastic_dent_ratio: f32,
    /// 欧拉板屈曲初始凹陷折减系数 `beta`。
    pub buckling_imperfection_beta: f32,
    /// 欧拉板屈曲折减下限系数 `gamma_min`。
    pub buckling_min_factor: f32,
    /// 局部冲量扩散每跳默认衰减系数 `alpha`（位于 `(0, 1]`）。
    pub hop_attenuation: f32,
    /// 接缝混合模式失效准则的归一化阈值。
    pub seam_damage_threshold: f32,
    /// 塑性凹陷量化倍率（将格尺寸比例映射为 `i16`）。
    pub dent_quant_scale: f32,
    /// 接缝不可逆损伤量化上限。
    pub damage_quant_max: u16,
    /// 战地焊接恢复的默认接缝效率倍率（相对基础效率）。
    pub repair_efficiency_factor: f32,
    /// 战地敲击整形单次降低凹陷幅值的比例（位于 `(0, 1]`）。
    pub repair_dent_reduction: f32,
}

impl Default for ArmorTuning {
    fn default() -> Self {
        Self {
            min_contact_duration_s: 0.002,
            max_contact_duration_s: 0.050,
            dent_collision_threshold_ratio: 0.15,
            max_plastic_dent_ratio: MAX_PLASTIC_DENT_RATIO,
            buckling_imperfection_beta: 0.50,
            buckling_min_factor: 0.25,
            hop_attenuation: 0.70,
            seam_damage_threshold: 1.0,
            dent_quant_scale: 1000.0,
            damage_quant_max: u16::MAX,
            repair_efficiency_factor: 0.50,
            repair_dent_reduction: 0.60,
        }
    }
}

impl ArmorTuning {
    /// 校验力学调参字段的有限性与边界。
    ///
    /// # Errors
    ///
    /// 任一字段越界、非有限或违背物理范围时返回 [`ArmorError::InvalidInput`]。
    pub fn validate(&self) -> Result<(), ArmorError> {
        if !self.min_contact_duration_s.is_finite()
            || !self.max_contact_duration_s.is_finite()
            || self.min_contact_duration_s <= 0.0
            || self.max_contact_duration_s < self.min_contact_duration_s
        {
            return Err(ArmorError::InvalidInput("接触持续时间截断区间无效".into()));
        }
        if !self.max_plastic_dent_ratio.is_finite()
            || !(0.0..=MAX_PLASTIC_DENT_RATIO).contains(&self.max_plastic_dent_ratio)
        {
            return Err(ArmorError::InvalidInput(
                "最大塑性凹陷比例超出硬上限".into(),
            ));
        }
        if !self.dent_collision_threshold_ratio.is_finite()
            || !(0.0..=self.max_plastic_dent_ratio).contains(&self.dent_collision_threshold_ratio)
        {
            return Err(ArmorError::InvalidInput("碰撞更新凹陷阈值越界".into()));
        }
        if !self.buckling_imperfection_beta.is_finite() || self.buckling_imperfection_beta < 0.0 {
            return Err(ArmorError::InvalidInput(
                "屈曲折减系数 beta 须为非负有限数".into(),
            ));
        }
        if !self.buckling_min_factor.is_finite() || !(0.0..=1.0).contains(&self.buckling_min_factor)
        {
            return Err(ArmorError::InvalidInput("屈曲折减下限须位于 [0, 1]".into()));
        }
        if !self.hop_attenuation.is_finite()
            || self.hop_attenuation <= 0.0
            || self.hop_attenuation > 1.0
        {
            return Err(ArmorError::InvalidInput("每跳衰减系数须位于 (0, 1]".into()));
        }
        if !self.seam_damage_threshold.is_finite() || self.seam_damage_threshold <= 0.0 {
            return Err(ArmorError::InvalidInput("接缝损伤阈值须为正有限数".into()));
        }
        if !self.dent_quant_scale.is_finite() || self.dent_quant_scale <= 0.0 {
            return Err(ArmorError::InvalidInput("凹陷量化倍率须为正有限数".into()));
        }
        if self.damage_quant_max == 0 {
            return Err(ArmorError::InvalidInput(
                "接缝损伤量化上限必须大于 0".into(),
            ));
        }
        if !self.repair_efficiency_factor.is_finite()
            || self.repair_efficiency_factor <= 0.0
            || self.repair_efficiency_factor > 1.0
        {
            return Err(ArmorError::InvalidInput("维修效率系数须位于 (0, 1]".into()));
        }
        if !self.repair_dent_reduction.is_finite()
            || self.repair_dent_reduction <= 0.0
            || self.repair_dent_reduction > 1.0
        {
            return Err(ArmorError::InvalidInput("整形降低比例须位于 (0, 1]".into()));
        }
        Ok(())
    }
}
