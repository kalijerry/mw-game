//! 核废料专用隔离管道校验与裂变→聚变燃料转化表。
//!
//! 强制隔离核废料管线与普通管线，拒绝任何混接与跨管线混输；
//! 同时提供从裂变乏燃料/液态废料到聚变启动料的确定性整数转化规则。

/// 管线种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipeKind {
    /// 普通工业管道，仅输送冷却液、水、蒸汽及聚变工作介质。
    Normal,
    /// 核废料专用隔离管道，仅输送核废料与乏燃料。
    InsulatedWaste,
}

/// 管道内输送的介质类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubstanceKind {
    /// 工业用水。
    Water,
    /// 蒸汽。
    Steam,
    /// 冷却液。
    Coolant,
    /// 放射性液态核废料。
    RadioactiveWaste,
    /// 乏燃料物质。
    DepletedFuel,
    /// 聚变甲料。
    FusionFeedA,
    /// 聚变乙料。
    FusionFeedB,
    /// 高温等离子。
    HotPlasma,
    /// 冷却等离子。
    CooledPlasma,
}

/// 核废料管道连接或输送校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipeError {
    /// 拒绝将核废料专用隔离管道与普通管道混接。
    MixedConnectionRejected,
    /// 拒绝通过普通管道输送放射性废料或乏燃料。
    WasteOnNormalPipe,
    /// 拒绝通过核废料专用管道输送非废料介质。
    NonWasteOnInsulatedPipe,
}

/// 校验两段管道是否允许对接。
pub const fn can_connect(from: PipeKind, to: PipeKind) -> Result<(), PipeError> {
    match (from, to) {
        (PipeKind::Normal, PipeKind::Normal)
        | (PipeKind::InsulatedWaste, PipeKind::InsulatedWaste) => Ok(()),
        (PipeKind::Normal, PipeKind::InsulatedWaste)
        | (PipeKind::InsulatedWaste, PipeKind::Normal) => Err(PipeError::MixedConnectionRejected),
    }
}

/// 判断介质是否属于需要隔离的核废料类。
pub const fn is_waste_substance(substance: SubstanceKind) -> bool {
    matches!(
        substance,
        SubstanceKind::RadioactiveWaste | SubstanceKind::DepletedFuel
    )
}

/// 校验指定管道是否允许输送某种介质。
pub const fn can_carry(pipe: PipeKind, substance: SubstanceKind) -> Result<(), PipeError> {
    match (pipe, is_waste_substance(substance)) {
        (PipeKind::InsulatedWaste, true) | (PipeKind::Normal, false) => Ok(()),
        (PipeKind::Normal, true) => Err(PipeError::WasteOnNormalPipe),
        (PipeKind::InsulatedWaste, false) => Err(PipeError::NonWasteOnInsulatedPipe),
    }
}

/// 液态核废料登记 id。
pub const WASTE_LIQUID_ID: &str = "base:fission_waste_liquid";
/// 同位素前体登记 id。
pub const ISOTOPE_PRECURSOR_ID: &str = "base:isotope_precursor";

/// 一条裂变副产向聚变原料转化的配方规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FusionConversion {
    /// 配方登记 id。
    pub id: &'static str,
    /// 输入物或流体登记 id。
    pub input_id: &'static str,
    /// 单批消耗输入数量。
    pub input_amount: u64,
    /// 产物登记 id。
    pub output_id: &'static str,
    /// 单批产出数量。
    pub output_amount: u64,
    /// 单批耗能（单位）。
    pub energy_cost_units: u64,
    /// 单批处理时长（毫秒）。
    pub duration_ms: u64,
}

/// 裂变→聚变跨阶段废料转化表。
pub const WASTE_TO_FUSION_TABLE: [FusionConversion; 3] = [
    FusionConversion {
        id: "base:reprocess_spent_rod",
        input_id: crate::power_fission_core::SPENT_ID,
        input_amount: 2,
        output_id: ISOTOPE_PRECURSOR_ID,
        output_amount: 1,
        energy_cost_units: 40_000,
        duration_ms: 8_000,
    },
    FusionConversion {
        id: "base:enrich_precursor_to_feed_a",
        input_id: ISOTOPE_PRECURSOR_ID,
        input_amount: 1,
        output_id: crate::power_fusion::FEED_IDS[0],
        output_amount: 100,
        energy_cost_units: 120_000,
        duration_ms: 12_000,
    },
    FusionConversion {
        id: "base:synthesize_waste_to_feed_b",
        input_id: WASTE_LIQUID_ID,
        input_amount: 500,
        output_id: crate::power_fusion::FEED_IDS[1],
        output_amount: 100,
        energy_cost_units: 90_000,
        duration_ms: 10_000,
    },
];

/// 按输入物登记 id 查找转化配方。
pub fn lookup_conversion(input_id: &str) -> Option<FusionConversion> {
    WASTE_TO_FUSION_TABLE
        .iter()
        .copied()
        .find(|entry| entry.input_id == input_id)
}

/// 批量转化计算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversionBatch {
    /// 命中的转化配方。
    pub recipe: FusionConversion,
    /// 可执行批次数。
    pub batches: u64,
    /// 消耗的输入总量。
    pub consumed_input: u64,
    /// 产出的目标总量。
    pub produced_output: u64,
    /// 剩余未满一批的输入量。
    pub remainder_input: u64,
    /// 总耗能（单位）。
    pub total_energy_cost_units: u64,
    /// 总处理时长（毫秒）。
    pub total_duration_ms: u64,
}

/// 计算给定输入存量下可执行的完整转化批次，未知输入返回 `None`。
pub fn convert_batch(input_id: &str, available_input: u64) -> Option<ConversionBatch> {
    let recipe = lookup_conversion(input_id)?;
    if recipe.input_amount == 0 {
        return None;
    }
    let batches = available_input / recipe.input_amount;
    let consumed_input = batches.saturating_mul(recipe.input_amount);
    Some(ConversionBatch {
        recipe,
        batches,
        consumed_input,
        produced_output: batches.saturating_mul(recipe.output_amount),
        remainder_input: available_input.saturating_sub(consumed_input),
        total_energy_cost_units: batches.saturating_mul(recipe.energy_cost_units),
        total_duration_ms: batches.saturating_mul(recipe.duration_ms),
    })
}

/// 面向界面的管道拒绝原因文本。
pub const fn error_text(err: PipeError) -> &'static str {
    match err {
        PipeError::MixedConnectionRejected => "禁止将核废料专用管道与普通管道混接",
        PipeError::WasteOnNormalPipe => "普通管道禁止输送核废料或乏燃料",
        PipeError::NonWasteOnInsulatedPipe => "核废料专用管道仅允许输送废料与乏燃料",
    }
}
