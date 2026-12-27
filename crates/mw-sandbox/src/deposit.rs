//! 天然矿的品位与产地：深处是富矿，挖一块另带一份本区的伴生。
//!
//! 全部只由方块决定，不记状态、不掷骰子。生存里手放回去的矿是另一个方块
//! （名字带 [`PLACED_SUFFIX`]，外观和掉落的原矿相同），不带伴生，反复放挖刷不出东西。

use mw_world::{BlockRegistry, Coord, Registry};

/// 手放回去的矿的方块名后缀。
pub const PLACED_SUFFIX: &str = ":placed";

/// 给表里已有的每种金属矿追加手放版本，属性照抄。装配方块表的最后一步调用，已登记的跳过。
pub fn register_placed_ores(blocks: &mut Registry) -> Result<(), String> {
    for name in METAL_ORE_BLOCKS {
        let placed = format!("{name}{PLACED_SUFFIX}");
        if blocks.lookup(&placed).is_some() {
            continue;
        }
        let Some(mut def) = blocks.lookup(name).and_then(|id| blocks.def(id)).cloned() else {
            continue;
        };
        def.name = placed;
        blocks.register(def)?;
    }
    Ok(())
}

/// 这个高度以下的矿是富矿。
pub const RICH_BELOW_Y: Coord = 32;
/// 一个矿区的边长（水平，格）。
pub const PROVINCE_SIZE: Coord = 256;

/// 分品位、分产地的金属矿方块。
pub const METAL_ORE_BLOCKS: [&str; 13] = [
    "base:ore_iron",
    "base:ore_copper",
    "base:ore_tin",
    "base:ore_zinc",
    "base:ore_nickel",
    "base:ore_lead",
    "base:ore_silver",
    "base:ore_gold",
    "base:ore_bauxite",
    "base:ore_chromium",
    "base:ore_uranium",
    "base:ore_titanium",
    "base:ore_tungsten",
];

/// 矿区种类，决定富矿带什么伴生。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Province {
    /// 硫化矿区。
    Sulfide,
    /// 石英脉区。
    Quartz,
    /// 重砂矿区。
    HeavySand,
}

impl Province {
    /// 全部种类。
    pub const ALL: [Self; 3] = [Self::Sulfide, Self::Quartz, Self::HeavySand];

    /// 富矿另带的物品键。
    pub const fn extra(self) -> &'static str {
        match self {
            Self::Sulfide => "powder_sulfur",
            Self::Quartz => "powder_quartz",
            Self::HeavySand => "heavy_sand",
        }
    }

    /// 说给玩家听的名字。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sulfide => "硫化矿区",
            Self::Quartz => "石英脉区",
            Self::HeavySand => "重砂矿区",
        }
    }

    /// 富矿带的东西，说给玩家听。
    pub const fn extra_name(self) -> &'static str {
        match self {
            Self::Sulfide => "硫",
            Self::Quartz => "石英",
            Self::HeavySand => "重砂",
        }
    }
}

/// `(x, z)` 所在的矿区。斜着排开，任何方向走出两格矿区就能碰到另外两种。
pub fn province(x: Coord, z: Coord) -> Province {
    let cell = x.div_euclid(PROVINCE_SIZE) + z.div_euclid(PROVINCE_SIZE);
    Province::ALL[cell.rem_euclid(3) as usize]
}

/// 这块是不是分品位的金属矿。
pub fn is_metal_ore_block(block: &str) -> bool {
    METAL_ORE_BLOCKS.contains(&block)
}

/// 挖 `pos` 处的 `block` 另带的物品键；不是金属矿或不够深返回 `None`。
pub fn rich_extra(block: &str, pos: [Coord; 3]) -> Option<&'static str> {
    (is_metal_ore_block(block) && pos[1] < RICH_BELOW_Y).then(|| province(pos[0], pos[2]).extra())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_deep_metal_ore_carries_the_province_extra() {
        assert_eq!(
            rich_extra("base:ore_tin", [0, 31, 0]),
            Some("powder_sulfur")
        );
        assert_eq!(rich_extra("base:ore_tin", [0, 32, 0]), None);
        assert_eq!(rich_extra("base:ore_coal", [0, 8, 0]), None);
        assert_eq!(rich_extra("base:stone", [0, 8, 0]), None);
    }

    #[test]
    fn placed_ore_carries_nothing_and_drops_the_same_ore() {
        let mut blocks = Registry::new();
        blocks
            .register(mw_world::BlockDef::solid("base:ore_iron", 1))
            .unwrap();
        register_placed_ores(&mut blocks).unwrap();
        register_placed_ores(&mut blocks).unwrap();
        assert_eq!(blocks.len(), 3, "空气加两种矿");
        assert!(blocks.lookup("base:ore_iron:placed").is_some());
        assert_eq!(rich_extra("base:ore_iron:placed", [0, 8, 0]), None);
        let items = crate::builtin().unwrap().0;
        assert_eq!(
            crate::mapping::drop_for_block(&items, "base:ore_iron:placed"),
            crate::mapping::drop_for_block(&items, "base:ore_iron")
        );
    }

    #[test]
    fn neighbouring_provinces_differ_on_both_axes_and_below_zero() {
        assert_eq!(province(0, 0), Province::Sulfide);
        assert_eq!(province(PROVINCE_SIZE, 0), Province::Quartz);
        assert_eq!(province(0, 2 * PROVINCE_SIZE), Province::HeavySand);
        assert_eq!(province(-1, 0), Province::HeavySand);
    }
}
