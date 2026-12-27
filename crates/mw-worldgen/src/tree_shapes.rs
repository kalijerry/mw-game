//! 树形与树种：每种生态长什么树。

use crate::biome::Biome;
use crate::land::Species;

/// 冠幅最大半径，区块要检查这么远的邻列。
pub const REACH: i64 = 4;

/// 树形。每种树按（相对树干顶的层高，半径）列出树冠。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 圆冠阔叶：森林、草原。
    Round,
    /// 塔形针叶：冻原、针叶林。
    Cone,
    /// 高大宽冠：蒸林。
    Tall,
    /// 低矮灌木。
    Shrub,
    /// 矮而宽：湿地。
    Squat,
    /// 两格见方的巨干，长针叶冠：赤杉。
    Giant,
    /// 短干大伞冠：紫冠树、疏林大树。
    Canopy,
    /// 两格见方的高干，顶上大冠：雨林。
    Jungle,
    /// 细高椭圆冠：白桦。
    Slender,
}

impl Shape {
    /// 全部树形。
    pub const ALL: [Shape; 9] = {
        use Shape::*;
        [
            Round, Cone, Tall, Shrub, Squat, Giant, Canopy, Jungle, Slender,
        ]
    };

    /// 该生态的树形，`h` 是这棵树自己的随机数。
    pub fn of(biome: Biome, h: u64) -> Shape {
        use Biome::*;
        let roll = h.rotate_left(36) % 10;
        match biome {
            Tundra | Taiga | SnowRidge => Shape::Cone,
            SteamForest => Shape::Tall,
            Scrub | GravelFlat => Shape::Shrub,
            Wetland => Shape::Squat,
            Redwood => Shape::Giant,
            Rainforest if roll < 3 => Shape::Jungle,
            Rainforest if roll < 6 => Shape::Tall,
            Rainforest => Shape::Squat,
            LavenderHills => Shape::Canopy,
            Grove if roll < 3 => Shape::Canopy,
            BirchForest => Shape::Slender,
            GoldenWood if roll < 6 => Shape::Slender,
            _ => Shape::Round,
        }
    }

    /// 树干高度范围：最小值与取值个数。
    pub const fn trunk(self) -> (i64, u64) {
        match self {
            Shape::Round => (4, 3),
            Shape::Cone => (6, 4),
            Shape::Tall => (9, 5),
            Shape::Shrub => (2, 2),
            Shape::Squat => (3, 2),
            Shape::Giant => (16, 8),
            Shape::Canopy => (4, 3),
            Shape::Jungle => (13, 6),
            Shape::Slender => (6, 3),
        }
    }

    /// 树干横截面边长。
    pub fn width(self) -> i64 {
        if matches!(self, Shape::Giant | Shape::Jungle) {
            2
        } else {
            1
        }
    }

    /// 树冠各层：（相对树干顶的层高，半径），自下而上。
    #[rustfmt::skip]
    pub fn crown(self) -> &'static [(i64, i64)] {
        match self {
            Shape::Round => &[(-2, 2), (-1, 2), (0, 1), (1, 1)],
            Shape::Cone => &[(-5, 2), (-4, 2), (-3, 1), (-2, 2), (-1, 1), (0, 1), (1, 0)],
            Shape::Tall => &[(-3, 2), (-2, 3), (-1, 3), (0, 2), (1, 1)],
            Shape::Shrub => &[(0, 1), (1, 0)],
            Shape::Squat => &[(-1, 3), (0, 2), (1, 1)],
            Shape::Giant => &[
                (-9, 2), (-8, 3), (-7, 1), (-6, 3), (-5, 2), (-4, 3), (-3, 1), (-2, 2),
                (-1, 1), (0, 2), (1, 1), (2, 0),
            ],
            Shape::Canopy => &[(-1, 3), (0, 4), (1, 3), (2, 2), (3, 1)],
            Shape::Jungle => &[(-6, 2), (-1, 3), (0, 3), (1, 2), (2, 1)],
            Shape::Slender => &[(-3, 1), (-2, 2), (-1, 2), (0, 1), (1, 1), (2, 0)],
        }
    }
}

/// 暖湿林里约八棵有一棵树脂树。
const RESIN_ONE_IN: u64 = 8;

/// 果树与特种树：（地貌，树种，每多少棵里出一棵）。排在前面的先掷。
const RARE: [(Biome, Species, u64); 16] = [
    (Biome::Meadow, Species::Fruit, 6),
    (Biome::Meadow, Species::Nut, 8),
    (Biome::Grove, Species::Nut, 6),
    (Biome::Grove, Species::Fruit, 8),
    (Biome::Highland, Species::Nut, 10),
    (Biome::Highland, Species::Maple, 8),
    (Biome::BirchForest, Species::Maple, 8),
    (Biome::GoldenWood, Species::Maple, 6),
    (Biome::Redwood, Species::Giant, 16),
    (Biome::Rainforest, Species::Citrus, 8),
    (Biome::FlowerPlain, Species::Citrus, 8),
    (Biome::FlowerPlain, Species::Fruit, 6),
    (Biome::Riverbank, Species::Palm, 6),
    (Biome::Wetland, Species::Fruit, 8),
    (Biome::Taiga, Species::Frost, 8),
    (Biome::SnowRidge, Species::Frost, 6),
];

/// 这棵树是不是果树或特种树。各条用哈希的不同位段掷，互不挤占。
fn rare(biome: Biome, h: u64) -> Option<Species> {
    RARE.iter()
        .enumerate()
        .find(|(i, (at, _, one_in))| *at == biome && h.rotate_left(7 + *i as u32 * 3) % one_in == 0)
        .map(|(_, r)| r.1)
}

/// 树种。
pub fn species(biome: Biome, h: u64) -> Species {
    use Biome::*;
    let odd = h.rotate_left(20) & 1 == 0;
    if let Some(found) = rare(biome, h) {
        return found;
    }
    match biome {
        SteamForest | Rainforest if h.rotate_left(44) % RESIN_ONE_IN == 0 => Species::Resin,
        Tundra | Taiga | SnowRidge => Species::Pine,
        SteamForest => Species::Steam,
        Highland | Grove if odd => Species::Birch,
        BirchForest => Species::Birch,
        Redwood => Species::Redwood,
        LavenderHills => Species::Violet,
        GoldenWood => Species::Golden,
        Rainforest => Species::Rain,
        _ => Species::Oak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crowns_stay_within_reach_above_ground_and_cover_the_trunk() {
        for s in Shape::ALL {
            let (min, _) = s.trunk();
            assert!(s
                .crown()
                .iter()
                .all(|(_, r)| *r >= 0 && *r + s.width() - 1 <= REACH));
            let lowest = s.crown().iter().map(|(dy, _)| *dy).min().unwrap();
            assert!(min + lowest >= 1, "{s:?}：树冠不能低过地面");
            assert!(
                s.crown().iter().any(|(dy, _)| *dy >= 1),
                "{s:?}：树顶要有叶"
            );
        }
    }

    #[test]
    fn every_rare_species_shows_up_in_its_biome() {
        for (biome, wanted, _) in RARE {
            let found = (0..4096u64)
                .map(|n| crate::hash::hash2(7, 0x501, n as i64, -(n as i64)))
                .any(|h| species(biome, h) == wanted);
            assert!(found, "{biome:?} 长不出 {wanted:?}");
        }
    }
}
