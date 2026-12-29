//! 纯底座切石机 1:1 / 1:2 精准切制规则表与批量切制计算。
//!
//! 覆盖石材、砖块、铜建材、方解石套组与浮冰砖套组的楼梯、半砖（1:2）、墙、柱、雕纹变体；
//! 依规则显式排除雪砖，不入切石机。

/// 切石机支持的建筑材料族。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CutFamily {
    /// 石材。
    Stone,
    /// 砖块。
    Brick,
    /// 铜建材。
    Copper,
    /// 方解石套组。
    Calcite,
    /// 浮冰砖套组。
    IceBrick,
}

impl CutFamily {
    /// 全部受支持材料族（固定顺序）。
    pub const ALL: [Self; 5] = [
        Self::Stone,
        Self::Brick,
        Self::Copper,
        Self::Calcite,
        Self::IceBrick,
    ];

    /// 材料族短标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Stone => "stone",
            Self::Brick => "brick",
            Self::Copper => "copper",
            Self::Calcite => "calcite",
            Self::IceBrick => "ice_brick",
        }
    }

    /// 从短标识解析材料族。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.slug() == slug)
    }

    /// 材料族对应的基准输入方块名。
    pub const fn input_block(self) -> &'static str {
        match self {
            Self::Stone => "base:stone",
            Self::Brick => "base:brick",
            Self::Copper => "base:copper_block",
            Self::Calcite => "base:calcite",
            Self::IceBrick => "base:ice_brick",
        }
    }
}

/// 切石机输出变体形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CutShape {
    /// 楼梯（1:1）。
    Stairs,
    /// 半砖（1:2）。
    Slab,
    /// 墙（1:1）。
    Wall,
    /// 柱（1:1）。
    Pillar,
    /// 雕纹方块（1:1）。
    Chiseled,
}

impl CutShape {
    /// 全部输出形态（固定顺序）。
    pub const ALL: [Self; 5] = [
        Self::Stairs,
        Self::Slab,
        Self::Wall,
        Self::Pillar,
        Self::Chiseled,
    ];

    /// 形态短标识。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Stairs => "stairs",
            Self::Slab => "slab",
            Self::Wall => "wall",
            Self::Pillar => "pillar",
            Self::Chiseled => "chiseled",
        }
    }

    /// 从短标识解析输出形态。
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.slug() == slug)
    }

    /// 单份输入产出的变体数量（半砖为 2，其余为 1）。
    pub const fn output_per_input(self) -> u32 {
        match self {
            Self::Slab => 2,
            Self::Stairs | Self::Wall | Self::Pillar | Self::Chiseled => 1,
        }
    }
}

/// 单条精准切制规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutRecipe {
    /// 所属材料族。
    pub family: CutFamily,
    /// 输入方块名。
    pub input: &'static str,
    /// 输出方块名。
    pub output: &'static str,
    /// 输出形态。
    pub shape: CutShape,
    /// 单份输入产出数量（1 或 2）。
    pub output_count: u32,
}

/// 连续批量切制的计算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutBatch {
    /// 输入方块名。
    pub input: &'static str,
    /// 输出方块名。
    pub output: &'static str,
    /// 实际消耗输入数量。
    pub consumed: u32,
    /// 实际产出输出数量。
    pub produced: u32,
}

/// 切石机规则校验与批量计算错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutError {
    /// 显式排除的材料（如雪砖），不入切石机。
    ExcludedMaterial,
    /// 未知或未收录的输入材料。
    UnknownInput,
    /// 输入数量必须大于 0。
    ZeroCount,
    /// 目标输出与输入材料不匹配。
    InvalidOutput,
    /// 批量产出数量超出 `u32` 上限。
    CountOverflow,
}

const fn r(
    family: CutFamily,
    input: &'static str,
    output: &'static str,
    shape: CutShape,
) -> CutRecipe {
    CutRecipe {
        family,
        input,
        output,
        shape,
        output_count: shape.output_per_input(),
    }
}

use CutFamily as F;
use CutShape as S;

/// 纯底座切石机完整规则表（5 材料族 × 5 形态 = 25 条）。
pub const CUT_RECIPES: [CutRecipe; 25] = [
    r(F::Stone, "base:stone", "base:stone_stairs", S::Stairs),
    r(F::Stone, "base:stone", "base:stone_slab", S::Slab),
    r(F::Stone, "base:stone", "base:stone_wall", S::Wall),
    r(F::Stone, "base:stone", "base:stone_pillar", S::Pillar),
    r(F::Stone, "base:stone", "base:stone_chiseled", S::Chiseled),
    r(F::Brick, "base:brick", "base:brick_stairs", S::Stairs),
    r(F::Brick, "base:brick", "base:brick_slab", S::Slab),
    r(F::Brick, "base:brick", "base:brick_wall", S::Wall),
    r(F::Brick, "base:brick", "base:brick_pillar", S::Pillar),
    r(F::Brick, "base:brick", "base:brick_chiseled", S::Chiseled),
    r(
        F::Copper,
        "base:copper_block",
        "base:copper_stairs",
        S::Stairs,
    ),
    r(F::Copper, "base:copper_block", "base:copper_slab", S::Slab),
    r(F::Copper, "base:copper_block", "base:copper_wall", S::Wall),
    r(
        F::Copper,
        "base:copper_block",
        "base:copper_pillar",
        S::Pillar,
    ),
    r(
        F::Copper,
        "base:copper_block",
        "base:copper_chiseled",
        S::Chiseled,
    ),
    r(F::Calcite, "base:calcite", "base:calcite_stairs", S::Stairs),
    r(F::Calcite, "base:calcite", "base:calcite_slab", S::Slab),
    r(F::Calcite, "base:calcite", "base:calcite_wall", S::Wall),
    r(F::Calcite, "base:calcite", "base:calcite_pillar", S::Pillar),
    r(
        F::Calcite,
        "base:calcite",
        "base:calcite_chiseled",
        S::Chiseled,
    ),
    r(
        F::IceBrick,
        "base:ice_brick",
        "base:ice_brick_stairs",
        S::Stairs,
    ),
    r(
        F::IceBrick,
        "base:ice_brick",
        "base:ice_brick_slab",
        S::Slab,
    ),
    r(
        F::IceBrick,
        "base:ice_brick",
        "base:ice_brick_wall",
        S::Wall,
    ),
    r(
        F::IceBrick,
        "base:ice_brick",
        "base:ice_brick_pillar",
        S::Pillar,
    ),
    r(
        F::IceBrick,
        "base:ice_brick",
        "base:ice_brick_chiseled",
        S::Chiseled,
    ),
];

/// 判断输入方块是否被明确排除在切石机之外（雪砖及其衍生变体不入切石机）。
pub fn is_excluded_input(input: &str) -> bool {
    let name = input.strip_prefix("base:").unwrap_or(input);
    name == "snow_brick" || name.starts_with("snow_brick_")
}

/// 列出指定输入方块可选的全部切制规则。
pub fn recipes_for_input(input: &str) -> Result<Vec<&'static CutRecipe>, CutError> {
    if is_excluded_input(input) {
        return Err(CutError::ExcludedMaterial);
    }
    let list: Vec<&'static CutRecipe> = CUT_RECIPES.iter().filter(|r| r.input == input).collect();
    if list.is_empty() {
        return Err(CutError::UnknownInput);
    }
    Ok(list)
}

/// 查找指定材料族与形态对应的规则。
pub fn recipe_for_family(family: CutFamily, shape: CutShape) -> &'static CutRecipe {
    CUT_RECIPES
        .iter()
        .find(|r| r.family == family && r.shape == shape)
        .expect("CUT_RECIPES covers every CutFamily and CutShape")
}

/// 校验并查找输入到输出的切制规则。
pub fn find_recipe(input: &str, output: &str) -> Result<&'static CutRecipe, CutError> {
    let candidates = recipes_for_input(input)?;
    candidates
        .into_iter()
        .find(|r| r.output == output)
        .ok_or(CutError::InvalidOutput)
}

/// 计算连续批量切制的消耗与产出数量。
pub fn cut_batch(input: &str, output: &str, input_count: u32) -> Result<CutBatch, CutError> {
    let recipe = find_recipe(input, output)?;
    if input_count == 0 {
        return Err(CutError::ZeroCount);
    }
    let produced = input_count
        .checked_mul(recipe.output_count)
        .ok_or(CutError::CountOverflow)?;
    Ok(CutBatch {
        input: recipe.input,
        output: recipe.output,
        consumed: input_count,
        produced,
    })
}
