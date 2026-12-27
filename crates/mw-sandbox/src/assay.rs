//! 条痕板认矿：拿条痕板敲地面，看脚下哪种矿最多、偏在哪一边、埋得多深。
//!
//! 只读世界、不记状态。矿的种类与火焰认矿同一张表，多给出方向和深浅，好缩小挖掘范围。

use mw_world::{BlockId, BlockPos};

use crate::campfire::FLAMES;
use crate::deposit::{province, Province, RICH_BELOW_Y};

/// 条痕板的物品键。
pub const STREAK_PLATE: &str = "streak_plate";
/// 探查的水平半径，格。
pub const RADIUS: i32 = 24;
/// 从敲的那一格往下多少格。
pub const DEPTH: i32 = 48;
/// 矿的重心离敲点这么近（水平，格）就算在正下方。
const NEAR: i64 = 5;

/// 一次敲击的结论。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    /// 最多的那种矿，是 [`FLAMES`] 里的下标。
    pub ore: usize,
    /// 偏向：北为 -z、东为 +x；正下方为 `None`。
    pub toward: Option<&'static str>,
    /// 深浅。
    pub depth: &'static str,
    /// 矿的重心所在的矿区。
    pub province: Province,
    /// 重心是否低到富矿的高度，和挖掘时带伴生的判定一致（见 [`crate::deposit`]）。
    pub rich: bool,
}

/// 敲 `at` 这一格。范围里没有能认的矿返回 `None`。
pub fn assay(
    ore_id: impl Fn(&str) -> Option<BlockId>,
    block_at: impl Fn(BlockPos) -> Option<BlockId>,
    at: BlockPos,
) -> Option<Finding> {
    let ids = FLAMES.map(|f| ore_id(f.ore_block));
    // 每种矿的块数和相对位置之和。
    let mut sums = [[0_i64; 4]; FLAMES.len()];
    for y in -DEPTH..=0 {
        for z in -RADIUS..=RADIUS {
            for x in -RADIUS..=RADIUS {
                let pos = at.offset([x, y, z]);
                let Some(block) = block_at(pos) else {
                    continue;
                };
                if let Some(i) = ids.iter().position(|id| *id == Some(block)) {
                    let add = [1, i64::from(x), i64::from(-y), i64::from(z)];
                    for (sum, v) in sums[i].iter_mut().zip(add) {
                        *sum += v;
                    }
                }
            }
        }
    }
    // 一样多时取表里靠前的。
    let ore = (0..FLAMES.len()).rev().max_by_key(|&i| sums[i][0])?;
    let [n, x, down, z] = sums[ore];
    (n > 0).then(|| Finding {
        ore,
        toward: toward(x / n, z / n),
        province: province(at.x + x / n, at.z + z / n),
        rich: at.y - down / n < RICH_BELOW_Y,
        depth: match down / n {
            ..=11 => "浅处",
            12..=27 => "中层",
            _ => "深处",
        },
    })
}

fn toward(x: i64, z: i64) -> Option<&'static str> {
    if x.abs() <= NEAR && z.abs() <= NEAR {
        return None;
    }
    // 一个方向不到另一个的一半时只报主方向。
    let east = (x.abs() * 2 >= z.abs()).then_some(x.signum());
    let south = (z.abs() * 2 >= x.abs()).then_some(z.signum());
    Some(match (east, south) {
        (Some(1), Some(1)) => "东南",
        (Some(1), Some(-1)) => "东北",
        (Some(-1), Some(1)) => "西南",
        (Some(-1), Some(-1)) => "西北",
        (Some(1), _) => "东",
        (Some(-1), _) => "西",
        (_, Some(1)) => "南",
        _ => "北",
    })
}

/// 结论说给玩家听的话。
pub fn describe(found: Option<Finding>) -> String {
    const NAMES: [&str; FLAMES.len()] = ["铜", "锡", "锌", "铁", "镍"];
    let Some(f) = found else {
        return "条痕板上没留下颜色：这附近没有能认出来的矿".into();
    };
    let ore = NAMES[f.ore];
    let place = match f.toward {
        Some(dir) => format!("条痕显出{ore}：多半在{dir}边的{}", f.depth),
        None => format!("条痕显出{ore}：就在脚下的{}", f.depth),
    };
    let (area, extra) = (f.province.name(), f.province.extra_name());
    if f.rich {
        format!("{place}。{area}的富矿，带{extra}")
    } else {
        format!("{place}。{area}，这一层是贫矿，往下的富矿带{extra}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ores: &[[mw_world::Coord; 3]]) -> Option<Finding> {
        assay(
            |name| (name == "base:ore_tin").then_some(BlockId(7)),
            |p| Some(BlockId(u32::from(ores.contains(&[p.x, p.y, p.z])) * 7)),
            BlockPos::new(0, 0, 0),
        )
    }

    #[test]
    fn reports_direction_and_depth_of_the_common_ore() {
        let found = at(&[[18, -30, -16], [20, -32, -18]]).unwrap();
        assert_eq!((found.toward, found.depth), (Some("东北"), "深处"));
        let found = at(&[[1, -3, 2]]).unwrap();
        assert_eq!((found.toward, found.depth), (None, "浅处"));
        let found = at(&[[-20, -15, 2]]).unwrap();
        assert_eq!((found.toward, found.depth), (Some("西"), "中层"));
    }

    #[test]
    fn grade_and_province_match_what_mining_gives() {
        let found = at(&[[1, -3, 2]]).unwrap();
        assert!(found.rich);
        assert_eq!(found.province, Province::Sulfide);
        assert!(describe(Some(found)).ends_with("硫化矿区的富矿，带硫"));
    }

    #[test]
    fn nothing_in_range_says_so() {
        assert_eq!(at(&[[40, -1, 0]]), None);
        assert!(describe(None).contains("没有"));
    }
}
