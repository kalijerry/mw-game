//! 铜建材 4 档自然氧化、涂蜡锁定、刮除与单字节存档编解码规则。
//!
//! 与 `building_palette_rules::OxidationStage` 配合，为 13 类铜建材提供统一的状态转换。

use crate::building_palette::OxidationStage;

/// 纯底座支持 4 档自然氧化与涂蜡锁定的铜建材家族。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CopperFamily {
    /// 铜块。
    Block,
    /// 切制铜块。
    Cut,
    /// 雕纹铜块。
    Chiseled,
    /// 铜格栅。
    Grate,
    /// 铜门。
    Door,
    /// 铜活板门。
    Trapdoor,
    /// 铜火把。
    Torch,
    /// 铜灯笼。
    Lantern,
    /// 铜链。
    Chain,
    /// 铜栏杆。
    Bars,
    /// 铜灯。
    Bulb,
    /// 铜箱。
    Chest,
    /// 铜傀儡雕像。
    Statue,
}

impl CopperFamily {
    /// 全部铜建材家族（固定顺序）。
    pub const ALL: [Self; 13] = [
        Self::Block,
        Self::Cut,
        Self::Chiseled,
        Self::Grate,
        Self::Door,
        Self::Trapdoor,
        Self::Torch,
        Self::Lantern,
        Self::Chain,
        Self::Bars,
        Self::Bulb,
        Self::Chest,
        Self::Statue,
    ];

    /// 不含 `base:`、`waxed_` 与氧化后缀的基础键名。
    pub const fn base_key(self) -> &'static str {
        match self {
            Self::Block => "copper_block",
            Self::Cut => "cut_copper",
            Self::Chiseled => "chiseled_copper",
            Self::Grate => "copper_grate",
            Self::Door => "copper_door",
            Self::Trapdoor => "copper_trapdoor",
            Self::Torch => "copper_torch",
            Self::Lantern => "copper_lantern",
            Self::Chain => "copper_chain",
            Self::Bars => "copper_bars",
            Self::Bulb => "copper_bulb",
            Self::Chest => "copper_chest",
            Self::Statue => "copper_golem_statue",
        }
    }
}

/// 铜建材的氧化阶段与涂蜡状态，支持单字节确定性存档编解码。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CopperState {
    /// 当前氧化阶段（0..=3）。
    pub stage: OxidationStage,
    /// 是否已涂蜡锁定自然氧化。
    pub waxed: bool,
}

impl CopperState {
    /// 编码为紧凑字节（低 2 位为氧化阶段，第 2 位为涂蜡标记，合法范围 `0..=7`）。
    pub const fn to_u8(self) -> u8 {
        let stage_bits = match self.stage {
            OxidationStage::Clean => 0,
            OxidationStage::Exposed => 1,
            OxidationStage::Weathered => 2,
            OxidationStage::Oxidized => 3,
        };
        let wax_bit = if self.waxed { 0b100 } else { 0 };
        stage_bits | wax_bit
    }

    /// 从单字节解码；超出 `0..=7` 的非法值返回 `None`。
    pub const fn from_u8(value: u8) -> Option<Self> {
        if value > 0b111 {
            return None;
        }
        let stage = match value & 0b11 {
            0 => OxidationStage::Clean,
            1 => OxidationStage::Exposed,
            2 => OxidationStage::Weathered,
            _ => OxidationStage::Oxidized,
        };
        let waxed = (value & 0b100) != 0;
        Some(Self { stage, waxed })
    }

    /// 在随机刻满足 `roll < threshold` 时推进一档自然氧化；已涂蜡或已完全氧化返回 `None`。
    pub const fn step_oxidation(self, roll: u32, threshold: u32) -> Option<Self> {
        if roll >= threshold {
            return None;
        }
        match self.stage.next(self.waxed) {
            Some(next) => Some(Self {
                stage: next,
                waxed: false,
            }),
            None => None,
        }
    }

    /// 尝试涂蜡锁定当前阶段；已经涂蜡则返回 `None`。
    pub const fn apply_wax(self) -> Option<Self> {
        match self.stage.apply_wax(self.waxed) {
            Some(waxed) => Some(Self {
                stage: self.stage,
                waxed,
            }),
            None => None,
        }
    }

    /// 尝试使用斧头刮蜡或降一档氧化层；原铜且未涂蜡返回 `None`。
    pub const fn scrape(self) -> Option<Self> {
        match self.stage.scrape(self.waxed) {
            Some((stage, waxed)) => Some(Self { stage, waxed }),
            None => None,
        }
    }

    /// 拼接完整方块名，如 `base:waxed_copper_grate_exposed`。
    pub fn block_name(self, family: CopperFamily) -> String {
        self.stage.format_block_name(family.base_key(), self.waxed)
    }
}

/// 解析铜建材方块名为 `(家族, 状态)`。
pub fn parse_copper_block(block: &str) -> Option<(CopperFamily, CopperState)> {
    let rest = block.strip_prefix("base:")?;
    let (waxed, rest) = match rest.strip_prefix("waxed_") {
        Some(stripped) => (true, stripped),
        None => (false, rest),
    };
    let (stage, base) = if let Some(b) = rest.strip_suffix("_exposed") {
        (OxidationStage::Exposed, b)
    } else if let Some(b) = rest.strip_suffix("_weathered") {
        (OxidationStage::Weathered, b)
    } else if let Some(b) = rest.strip_suffix("_oxidized") {
        (OxidationStage::Oxidized, b)
    } else {
        (OxidationStage::Clean, rest)
    };
    let family = CopperFamily::ALL
        .into_iter()
        .find(|f| f.base_key() == base)?;
    Some((family, CopperState { stage, waxed }))
}

/// 对铜建材方块执行一次确定性随机刻氧化推进。
pub fn advance_copper_block(block: &str, roll: u32, threshold: u32) -> Option<String> {
    let (family, state) = parse_copper_block(block)?;
    Some(state.step_oxidation(roll, threshold)?.block_name(family))
}

/// 对铜建材方块执行蜂蜡涂蜡。
pub fn wax_copper_block(block: &str) -> Option<String> {
    let (family, state) = parse_copper_block(block)?;
    Some(state.apply_wax()?.block_name(family))
}

/// 对铜建材方块执行斧头刮除（优先去蜡，其次降一档氧化）。
pub fn scrape_copper_block(block: &str) -> Option<String> {
    let (family, state) = parse_copper_block(block)?;
    Some(state.scrape()?.block_name(family))
}
