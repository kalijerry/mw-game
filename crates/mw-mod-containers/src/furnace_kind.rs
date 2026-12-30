//! 纯底座熔炉类型分流、燃熄外观映射与耗时/燃料倍率规则。
//!
//! 通用熔炉（`base:furnace`）默认映射到 [`FurnaceKind::Standard`]，与既有熔炉存档完全兼容。
//! 高速炼矿炉（`Blast`）仅接受矿石、粗矿与金属废料，高速烤食炉（`Smoker`）仅接受生食，
//! 二者均以 2× 速度烧炼且燃料消耗同步加倍（确定性整数运算，耗时最少 1ms）。

/// 纯底座熔炉类型。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FurnaceKind {
    /// 通用熔炉（`base:furnace`），接受全部有效输入，1× 速度、1× 燃料消耗。
    #[default]
    Standard,
    /// 高速炼矿炉（`base:blast_furnace`），仅接受矿石、粗矿与金属废料，2× 速度、2× 燃料消耗。
    Blast,
    /// 高速烤食炉（`base:smoker`），仅接受生食，2× 速度、2× 燃料消耗。
    Smoker,
}

const RAW_ORES: &[&str] = &[
    "raw_ore",
    "raw_copper",
    "raw_iron",
    "raw_tin",
    "raw_zinc",
    "raw_nickel",
    "raw_gold",
    "raw_silver",
    "raw_lead",
    "raw_tungsten",
];

const RAW_FOODS: &[&str] = &[
    "raw_fish",
    "raw_meat",
    "raw_pork",
    "raw_beef",
    "raw_chicken",
    "raw_mutton",
    "raw_rabbit",
    "raw_venison",
    "raw_kelp",
    "raw_potato",
    "egg",
];

impl FurnaceKind {
    /// 全部三种熔炉类型。
    pub const ALL: [Self; 3] = [Self::Standard, Self::Blast, Self::Smoker];

    /// 返回炉型对应的熄灭态方块名。
    pub const fn block_name(self) -> &'static str {
        match self {
            Self::Standard => "base:furnace",
            Self::Blast => "base:blast_furnace",
            Self::Smoker => "base:smoker",
        }
    }

    /// 返回炉型对应的燃烧态发光方块名。
    pub const fn lit_block_name(self) -> &'static str {
        match self {
            Self::Standard => "base:furnace_lit",
            Self::Blast => "base:blast_furnace_lit",
            Self::Smoker => "base:smoker_lit",
        }
    }

    /// 按是否正在燃烧返回对应的方块名。
    pub const fn block_for_lit(self, lit: bool) -> &'static str {
        if lit {
            self.lit_block_name()
        } else {
            self.block_name()
        }
    }

    /// 判断方块名是否为燃烧态炉具。
    pub fn is_lit_block(name: &str) -> bool {
        matches!(
            name,
            "base:furnace_lit"
                | "furnace_lit"
                | "base:blast_furnace_lit"
                | "blast_furnace_lit"
                | "base:smoker_lit"
                | "smoker_lit"
        )
    }

    /// 由方块名解析炉型，兼容既有 `base:furnace`、升级档位与 `_lit` 燃烧态。
    ///
    /// 未知方块或非 `base:` 命名空间返回 `None`。
    pub fn from_block_name(name: &str) -> Option<Self> {
        match name {
            "base:furnace" | "furnace" | "base:furnace_lit" | "furnace_lit" | "base:furnace_t2"
            | "furnace_t2" | "base:furnace_t3" | "furnace_t3" => Some(Self::Standard),
            "base:blast_furnace"
            | "blast_furnace"
            | "base:blast_furnace_lit"
            | "blast_furnace_lit" => Some(Self::Blast),
            "base:smoker" | "smoker" | "base:smoker_lit" | "smoker_lit" => Some(Self::Smoker),
            _ => None,
        }
    }

    /// 判断给定物品键是否允许放入当前炉型的输入槽。
    ///
    /// 空字符串或纯空白键一律拒绝；`Standard` 接受其余全部物品；
    /// `Blast` 仅接受矿石/粗矿/金属废料；`Smoker` 仅接受生食。
    pub fn accepts_input(self, item_key: &str) -> bool {
        let key = item_key.trim();
        if key.is_empty() {
            return false;
        }
        let bare = key.strip_prefix("base:").unwrap_or(key);
        match self {
            Self::Standard => true,
            Self::Blast => is_blast_input(bare),
            Self::Smoker => is_raw_food(bare),
        }
    }

    /// 输入槽拒收时的提示文案。
    pub const fn reject_input_reason(self) -> &'static str {
        match self {
            Self::Standard => "该物品无法放入熔炉",
            Self::Blast => "炼矿炉只接收矿石、粗矿与金属废料",
            Self::Smoker => "烤食炉只接收生食",
        }
    }

    /// 计算当前炉型的实际烧炼/烤制耗时（毫秒）。
    ///
    /// `Blast` 与 `Smoker` 为 `Standard` 的一半（2× 速度），采用确定性整数除法且最少 1ms。
    pub const fn cook_duration_ms(self, base_ms: u64) -> u64 {
        let raw = match self {
            Self::Standard => base_ms,
            Self::Blast | Self::Smoker => base_ms / 2,
        };
        if raw == 0 {
            1
        } else {
            raw
        }
    }

    /// 燃料消耗倍率：`Blast` 与 `Smoker` 随 2× 烧炼速度同步加倍。
    pub const fn fuel_rate(self) -> u64 {
        match self {
            Self::Standard => 1,
            Self::Blast | Self::Smoker => 2,
        }
    }
}

fn is_blast_input(bare: &str) -> bool {
    bare.ends_with("_ore")
        || bare.starts_with("ore_")
        || bare.ends_with("_scrap")
        || bare.starts_with("scrap_")
        || RAW_ORES.contains(&bare)
}

fn is_raw_food(bare: &str) -> bool {
    RAW_FOODS.contains(&bare)
}
