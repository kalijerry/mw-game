//! 熬釜基料：每种对应一个基料物品和一种药剂。

/// 熬釜基料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// 速作。
    Swift,
    /// 轻足。
    Light,
    /// 坚韧。
    Hardy,
    /// 明视。
    Keen,
    /// 巧手。
    Deft,
    /// 水息。
    Breath,
    /// 耐热。
    Heat,
    /// 采集。
    Forage,
}
impl Base {
    /// 基料物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Swift => "base:brew_base_swift",
            Self::Light => "base:brew_base_light",
            Self::Hardy => "base:brew_base_hardy",
            Self::Keen => "base:brew_base_keen",
            Self::Deft => "base:brew_base_deft",
            Self::Breath => "base:brew_base_breath",
            Self::Heat => "base:brew_base_heat",
            Self::Forage => "base:brew_base_forage",
        }
    }
    /// 产出药剂标识。
    pub fn potion_id(self) -> &'static str {
        match self {
            Self::Swift => "base:potion_swift",
            Self::Light => "base:potion_light",
            Self::Hardy => "base:potion_hardy",
            Self::Keen => "base:potion_keen",
            Self::Deft => "base:potion_deft",
            Self::Breath => "base:potion_breath",
            Self::Heat => "base:potion_heat",
            Self::Forage => "base:potion_forage",
        }
    }
}
