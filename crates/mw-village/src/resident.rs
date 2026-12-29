//! 村民：13 行当、五级交易阶位与工厂预留岗位。

use serde::{Deserialize, Serialize};

/// 村民的行当（完整 13 行当）。
///
/// 旧存档与旧货单里使用的 `smith` 与 `peddler` 分别反序列化为 [`Self::Toolsmith`] 与 [`Self::Shepherd`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profession {
    /// 农夫：收购野果/菌菇（装包后含粮蛋肉），出售种子、树苗与熟食。
    Farmer,
    /// 石匠：收购石料沙土，出售石制建材与灯具。
    Mason,
    /// 工具匠（兼容旧称 `smith`）：收购煤与矿石，出售工具与低一代金属。
    #[serde(alias = "smith")]
    Toolsmith,
    /// 渔夫：收购生鱼与纤维，出售烤鱼、鱼竿与船只。
    Fisherman,
    /// 牧羊人（兼容旧称 `peddler`）：收购生态特产，出售染料、布块与地毯。
    #[serde(alias = "peddler")]
    Shepherd,
    /// 制箭师：收购木棒与砾石，出售箭矢、弓弩与靶块。
    Fletcher,
    /// 图书管理员：收购空白卷轴与木板，出售书架、铭刻台与确定性铭文卷轴。
    Librarian,
    /// 制图师：收购沙与玻璃板，出售神庙/府邸/试炼/露营探险图。
    Cartographer,
    /// 牧师：收购红菇与硫矿，出售石英、荧光蕨与青铜钟。
    Cleric,
    /// 护甲匠：收购煤炭，出售各阶护甲与木盾。
    Armorer,
    /// 武器匠：收购煤炭，出售各阶近战武器与锻砧。
    Weaponsmith,
    /// 屠夫：收购浆果与木炭，出售熟肉、熏肉与烤食炉。
    Butcher,
    /// 皮匠：收购植物纤维，出售布袋、背包与鞍。
    Leatherworker,
}

impl Profession {
    /// 全部 13 个行当，固定顺序。前三位保持农夫、石匠、工具匠以兼容既有测试与小村入住次序。
    pub const ALL: [Profession; 13] = [
        Self::Farmer,
        Self::Mason,
        Self::Toolsmith,
        Self::Fisherman,
        Self::Shepherd,
        Self::Fletcher,
        Self::Librarian,
        Self::Cartographer,
        Self::Cleric,
        Self::Armorer,
        Self::Weaponsmith,
        Self::Butcher,
        Self::Leatherworker,
    ];

    /// 本地化键名。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Farmer => "ui.trade.farmer",
            Self::Mason => "ui.trade.mason",
            Self::Toolsmith => "ui.trade.toolsmith",
            Self::Fisherman => "ui.trade.fisherman",
            Self::Shepherd => "ui.trade.shepherd",
            Self::Fletcher => "ui.trade.fletcher",
            Self::Librarian => "ui.trade.librarian",
            Self::Cartographer => "ui.trade.cartographer",
            Self::Cleric => "ui.trade.cleric",
            Self::Armorer => "ui.trade.armorer",
            Self::Weaponsmith => "ui.trade.weaponsmith",
            Self::Butcher => "ui.trade.butcher",
            Self::Leatherworker => "ui.trade.leatherworker",
        }
    }
}

/// 村民五级交易阶位（新手至大师）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TradeTier {
    /// 1 级：新手。
    Novice = 1,
    /// 2 级：学徒。
    Apprentice = 2,
    /// 3 级：老手。
    Journeyman = 3,
    /// 4 级：专家。
    Expert = 4,
    /// 5 级：大师。
    Master = 5,
}

impl TradeTier {
    /// 各级累计经验门槛。
    pub const THRESHOLDS: [u32; 5] = [0, 10, 70, 150, 250];

    /// 根据累计交易经验得出阶位。
    pub const fn from_xp(xp: u32) -> Self {
        if xp >= Self::THRESHOLDS[4] {
            Self::Master
        } else if xp >= Self::THRESHOLDS[3] {
            Self::Expert
        } else if xp >= Self::THRESHOLDS[2] {
            Self::Journeyman
        } else if xp >= Self::THRESHOLDS[1] {
            Self::Apprentice
        } else {
            Self::Novice
        }
    }

    /// 阶位数字（`1..=5`）。
    pub const fn level(self) -> u8 {
        self as u8
    }

    /// 升到下一级需要的累计经验；大师返回 `None`。
    pub const fn next_xp(self) -> Option<u32> {
        match self {
            Self::Novice => Some(Self::THRESHOLDS[1]),
            Self::Apprentice => Some(Self::THRESHOLDS[2]),
            Self::Journeyman => Some(Self::THRESHOLDS[3]),
            Self::Expert => Some(Self::THRESHOLDS[4]),
            Self::Master => None,
        }
    }

    /// 阶位本地化键。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Novice => "ui.trade.tier.1",
            Self::Apprentice => "ui.trade.tier.2",
            Self::Journeyman => "ui.trade.tier.3",
            Self::Expert => "ui.trade.tier.4",
            Self::Master => "ui.trade.tier.5",
        }
    }
}

/// 工厂里的村民岗位。加成由工厂一侧计算，村庄只记录谁在岗。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Post {
    /// 工程师。
    Engineer,
    /// 质检员。
    Inspector,
    /// 调度员。
    Dispatcher,
}

/// 一位村民。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resident {
    /// 世界内唯一的编号。
    pub id: u64,
    /// 名字。
    pub name: String,
    /// 行当。
    pub profession: Profession,
    /// 受雇的工厂岗位；没受雇时为空。
    #[serde(default)]
    pub post: Option<Post>,
}
