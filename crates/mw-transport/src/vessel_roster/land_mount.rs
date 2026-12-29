//! 陆地与熔岩坐骑规格、驮兽商队（10 只上限）与骏马遗传属性确定性计算。

/// 驮兽商队领队之外最多跟随的驮兽数量。
pub const CARAVAN_MAX_FOLLOWERS: usize = 10;
/// 驴/骡鞍袋箱的固定格数。
pub const PACK_BAG_SLOTS: usize = 15;
/// 驮兽毯饰可选颜色数量。
pub const CARAVAN_DRAPE_COLORS: u8 = 16;

/// 陆地与熔岩坐骑种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MountSpecies {
    /// 骏马（遗传属性 + 马铠）。
    Steed,
    /// 驴（15 格鞍袋箱）。
    Burro,
    /// 骡（15 格鞍袋箱）。
    Mule,
    /// 骆驼（双人同乘、蓄力前冲、高身位防矮型敌怪）。
    DesertCamel,
    /// 旱尸骆驼变体。
    AridCamel,
    /// 驮兽（商队 + 16 色毯饰 + 力量箱格）。
    PackBeast,
    /// 猪（需钓竿引导）。
    Hog,
    /// 熔岩行者（踏熔岩行走 + 需菌竿引导）。
    MagmaWalker,
}

/// 坐骑种类的静态规则规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MountSpec {
    /// 最大骑乘人数。
    pub max_riders: u8,
    /// 固定鞍袋箱格数（驮兽按力量计算）。
    pub saddle_bag_slots: usize,
    /// 是否支持蓄力前冲。
    pub dash_capable: bool,
    /// 是否拥有高身位保护（防矮型近战）。
    pub high_clearance: bool,
    /// 是否能在熔岩表面行走。
    pub lava_safe: bool,
    /// 是否必须手持专用引导竿操控。
    pub guide_item_required: bool,
    /// 是否支持穿戴马铠。
    pub supports_armor: bool,
    /// 是否支持 16 色毯饰。
    pub supports_drape: bool,
}

impl MountSpecies {
    /// 返回该坐骑种类的静态规则规格。
    pub const fn spec(self) -> MountSpec {
        let (max_riders, saddle_bag_slots, flags) = match self {
            Self::Steed => (1, 0, 0b01_0000),
            Self::Burro | Self::Mule => (1, PACK_BAG_SLOTS, 0),
            Self::DesertCamel | Self::AridCamel => (2, 0, 0b00_0011),
            Self::PackBeast => (0, 0, 0b10_0000),
            Self::Hog => (1, 0, 0b00_1000),
            Self::MagmaWalker => (1, 0, 0b00_1100),
        };
        MountSpec {
            max_riders,
            saddle_bag_slots,
            dash_capable: flags & 1 != 0,
            high_clearance: flags & 2 != 0,
            lava_safe: flags & 4 != 0,
            guide_item_required: flags & 8 != 0,
            supports_armor: flags & 16 != 0,
            supports_drape: flags & 32 != 0,
        }
    }
}

/// 16 色驮兽毯饰编号（`0..16`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DrapeColor(u8);

impl DrapeColor {
    /// 构造合法毯饰色号；超出 `0..16` 返回 `None`。
    pub const fn new(code: u8) -> Option<Self> {
        if code < CARAVAN_DRAPE_COLORS {
            Some(Self(code))
        } else {
            None
        }
    }

    /// 获取原始色号。
    pub const fn code(self) -> u8 {
        self.0
    }
}

/// 驮兽个体配置（力量 1..=5 决定挂载箱格数）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackBeastState {
    /// 负重力量等级（1..=5）。
    pub strength: u8,
    /// 当前穿戴的毯饰颜色。
    pub drape: Option<DrapeColor>,
    /// 是否已加装鞍箱。
    pub chested: bool,
}

impl PackBeastState {
    /// 创建驮兽配置（力量钳制在 `1..=5`）。
    pub const fn new(strength: u8, drape: Option<DrapeColor>, chested: bool) -> Self {
        Self {
            strength: clamp_u32(strength as u32, 1, 5) as u8,
            drape,
            chested,
        }
    }

    /// 计算当前鞍箱格数（每点力量 3 格，未挂箱为 0）。
    pub const fn cargo_slots(&self) -> usize {
        if self.chested {
            self.strength as usize * 3
        } else {
            0
        }
    }
}

/// 驮兽商队管理错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaravanError {
    /// 已达 10 只跟随上限。
    Full,
    /// 不能将领队加入跟随者列表。
    IsLeader,
    /// 该驮兽已在商队中。
    DuplicateFollower,
}

/// 牵 1 带至多 10 只的驮兽商队名单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaravanRoster {
    /// 被牵引的领队实体编号。
    pub leader_id: u64,
    /// 跟随者实体编号列表（最多 10 只）。
    pub followers: Vec<u64>,
}

impl CaravanRoster {
    /// 创建新的商队名单。
    pub const fn new(leader_id: u64) -> Self {
        Self {
            leader_id,
            followers: Vec::new(),
        }
    }

    /// 添加一只跟随驮兽；超过 10 只上限返回 `CaravanError::Full`。
    pub fn add_follower(&mut self, id: u64) -> Result<(), CaravanError> {
        if id == self.leader_id {
            return Err(CaravanError::IsLeader);
        }
        if self.followers.contains(&id) {
            return Err(CaravanError::DuplicateFollower);
        }
        if self.followers.len() >= CARAVAN_MAX_FOLLOWERS {
            return Err(CaravanError::Full);
        }
        self.followers.push(id);
        Ok(())
    }

    /// 移除指定跟随者。
    pub fn remove_follower(&mut self, id: u64) -> bool {
        self.followers
            .iter()
            .position(|&x| x == id)
            .map(|i| self.followers.remove(i))
            .is_some()
    }

    /// 当前跟随者数量。
    pub fn len(&self) -> usize {
        self.followers.len()
    }

    /// 是否没有跟随者。
    pub fn is_empty(&self) -> bool {
        self.followers.is_empty()
    }
}

/// 骏马可遗传基础属性（纯整数单位，确保跨平台确定性）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteedTraits {
    /// 最大生命值（15..=30）。
    pub max_hp: u16,
    /// 奔跑速度（毫格/秒，4500..=14500）。
    pub speed_milli: u32,
    /// 起跳初速（毫格/秒，4000..=10000）。
    pub jump_milli: u32,
}

impl SteedTraits {
    /// 将属性钳制到合法区间。
    pub const fn clamp(self) -> Self {
        Self {
            max_hp: clamp_u32(self.max_hp as u32, 15, 30) as u16,
            speed_milli: clamp_u32(self.speed_milli, 4_500, 14_500),
            jump_milli: clamp_u32(self.jump_milli, 4_000, 10_000),
        }
    }

    /// 由双亲属性与确定性种子派生子代属性（取父母与基准采样均值）。
    pub const fn inherit_deterministic(a: Self, b: Self, seed: u64) -> Self {
        let (a, b) = (a.clamp(), b.clamp());
        let s_hp = 15 + (splitmix64(seed) % 16) as u16;
        let s_sp = 4_500 + (splitmix64(seed.wrapping_add(1)) % 10_001) as u32;
        let s_jp = 4_000 + (splitmix64(seed.wrapping_add(2)) % 6_001) as u32;
        Self {
            max_hp: (a.max_hp + b.max_hp + s_hp) / 3,
            speed_milli: (a.speed_milli + b.speed_milli + s_sp) / 3,
            jump_milli: (a.jump_milli + b.jump_milli + s_jp) / 3,
        }
        .clamp()
    }
}

const fn clamp_u32(v: u32, lo: u32, hi: u32) -> u32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
