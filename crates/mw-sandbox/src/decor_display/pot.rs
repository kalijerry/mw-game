//! 花盆合法栽植表与饰纹陶罐（4 面陶片拼装、单组储物、比较器满度与弹射物碎裂）。

use super::DisplayError;

/// 饰纹陶罐的 4 个侧面数量。
pub const POT_FACE_COUNT: usize = 4;
/// 饰纹陶罐默认单组容量。
pub const DEFAULT_POT_CAPACITY: u16 = 64;
/// 饰纹陶罐素面碎裂掉落的基础陶砖键名。
pub const PLAIN_POT_BRICK_KEY: &str = "base:clay_brick";
/// 比较器最大输出信号。
pub const MAX_DISPLAY_SIGNAL: u8 = 15;

/// 花盆合法栽植物品键名表（花、树苗、菌、仙人掌、竹等）。
pub const POTTABLE_ITEMS: &[&str] = &[
    "meadow_flower",
    "red_tulip",
    "blue_orchid",
    "sun_daisy",
    "oak_sapling",
    "pine_sapling",
    "birch_sapling",
    "brown_fungus",
    "red_fungus",
    "desert_cactus",
    "bamboo_shoot",
    "fern_sprig",
    "cave_root",
];

/// 判断指定物品是否可栽入花盆。
pub fn is_pottable(item_key: &str) -> bool {
    POTTABLE_ITEMS.contains(&item_key)
}

/// 花盆：仅接受 [`POTTABLE_ITEMS`] 中的植物。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlowerPot {
    plant: Option<String>,
}

impl FlowerPot {
    /// 创建空花盆。
    pub fn new() -> Self {
        Self::default()
    }
    /// 当前栽植的植物键名。
    pub fn current(&self) -> Option<&str> {
        self.plant.as_deref()
    }
    /// 栽植植物；已占用或不在合法表内则拒绝。
    pub fn plant(&mut self, item_key: impl Into<String>) -> Result<(), DisplayError> {
        if self.plant.is_some() {
            return Err(DisplayError::PotOccupied);
        }
        let key = item_key.into();
        if !is_pottable(&key) {
            return Err(DisplayError::NotPottable(key));
        }
        self.plant = Some(key);
        Ok(())
    }
    /// 取出植物。
    pub fn take(&mut self) -> Option<String> {
        self.plant.take()
    }
}

/// 饰纹陶罐 4 个可贴陶片的侧面。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PotFace {
    /// 正面。
    Front = 0,
    /// 右侧。
    Right = 1,
    /// 背面。
    Back = 2,
    /// 左侧。
    Left = 3,
}

/// 饰纹陶罐被弹射物击碎后的掉落物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PotDrop {
    /// 4 面对应的掉落物（贴有陶片掉原陶片，素面掉 [`PLAIN_POT_BRICK_KEY`]）。
    pub wall_pieces: Vec<String>,
    /// 罐内原有的单组储物。
    pub contents: Option<(String, u16)>,
}

/// 饰纹陶罐：4 面陶片自由拼装、单组储物、比较器读满度（`0..=15`）与弹射物碎裂。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecoratedPot {
    shards: [Option<String>; POT_FACE_COUNT],
    stored: Option<(String, u16)>,
    max_stack: u16,
}

impl DecoratedPot {
    /// 使用默认 64 格容量创建饰纹陶罐。
    pub fn new(shards: [Option<String>; POT_FACE_COUNT]) -> Self {
        Self {
            shards,
            stored: None,
            max_stack: DEFAULT_POT_CAPACITY,
        }
    }
    /// 指定容量上限创建饰纹陶罐。
    pub fn with_capacity(
        shards: [Option<String>; POT_FACE_COUNT],
        max_stack: u16,
    ) -> Result<Self, DisplayError> {
        if max_stack == 0 {
            return Err(DisplayError::InvalidPotCapacity(0));
        }
        Ok(Self {
            shards,
            stored: None,
            max_stack,
        })
    }
    /// 设置指定面的陶片（`None` 表示素面陶砖）。
    pub fn set_shard(&mut self, face: PotFace, shard: Option<String>) {
        self.shards[face as usize] = shard;
    }
    /// 读取指定面的陶片键名。
    pub fn shard(&self, face: PotFace) -> Option<&str> {
        self.shards[face as usize].as_deref()
    }
    /// 读取当前陶罐的单组容量上限。
    pub fn max_stack(&self) -> u16 {
        self.max_stack
    }
    /// 读取当前罐内储物。
    pub fn stored(&self) -> Option<(&str, u16)> {
        self.stored.as_ref().map(|(k, c)| (k.as_str(), *c))
    }
    /// 向单组储物槽放入物品，返回实际接收数量；混放不同物品报错。
    pub fn insert(&mut self, item_key: &str, count: u16) -> Result<u16, DisplayError> {
        if count == 0 {
            return Ok(0);
        }
        match &mut self.stored {
            Some((existing, qty)) if existing != item_key => Err(DisplayError::PotItemMismatch {
                existing: existing.clone(),
                attempted: item_key.to_string(),
            }),
            Some((_, qty)) => {
                let take = count.min(self.max_stack.saturating_sub(*qty));
                *qty += take;
                Ok(take)
            }
            None => {
                let take = count.min(self.max_stack);
                self.stored = Some((item_key.to_string(), take));
                Ok(take)
            }
        }
    }
    /// 从罐内取出至多 `count` 个物品。
    pub fn take(&mut self, count: u16) -> Option<(String, u16)> {
        if count == 0 {
            return None;
        }
        let (key, qty) = self.stored.as_mut()?;
        let removed = count.min(*qty);
        *qty -= removed;
        let out_key = key.clone();
        if *qty == 0 {
            self.stored = None;
        }
        Some((out_key, removed))
    }
    /// 比较器输出满度：空罐 `0`，非空按比例映射至 `1..=15`。
    pub fn comparator_signal(&self) -> u8 {
        match &self.stored {
            None => 0,
            Some((_, qty)) => {
                let scaled = (u32::from(*qty) * u32::from(MAX_DISPLAY_SIGNAL - 1))
                    / u32::from(self.max_stack);
                (1 + scaled as u8).min(MAX_DISPLAY_SIGNAL)
            }
        }
    }
    /// 模拟弹射物击碎陶罐，返回 4 面陶片/陶砖与罐内全部物品。
    pub fn shatter_by_projectile(self) -> PotDrop {
        let wall_pieces = self
            .shards
            .into_iter()
            .map(|s| s.unwrap_or_else(|| PLAIN_POT_BRICK_KEY.to_string()))
            .collect();
        PotDrop {
            wall_pieces,
            contents: self.stored,
        }
    }
}
