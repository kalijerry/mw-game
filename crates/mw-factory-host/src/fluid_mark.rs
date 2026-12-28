//! 流体管里液流的画面数据：哪格有液体、往哪头流、什么颜色。
//!
//! 和在途货一样随 `MWG1` 回给客户端。

use crate::{item_color, FactoryState};
use mw_world::{BlockPos, Coord};

/// 一格有液体的管。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidMark {
    /// 管格。
    pub cell: [Coord; 3],
    /// 上游的相邻格；线头没有。
    pub from: Option<[Coord; 3]>,
    /// 下游的相邻格；线尾没有。
    pub to: Option<[Coord; 3]>,
    /// 0xRRGGBB。
    pub color: u32,
    /// 在流。停着的液体原地不动。
    pub flowing: bool,
}

/// 常见流体按本色画，其余和物品同一套取色。
const NATURAL: [(&str, u32); 5] = [
    ("water", 0x5cc8ff),
    ("steam", 0xe8f0f4),
    ("lava", 0xff6a1a),
    ("oil", 0x5a4630),
    ("creosote", 0x8a6a2a),
];

/// 流体名到颜色。
pub fn fluid_color(key: &str) -> u32 {
    let natural = NATURAL
        .iter()
        .find(|(word, _)| key.split('_').any(|part| part == *word));
    natural.map_or_else(|| item_color(key), |&(_, color)| color)
}

impl FactoryState {
    /// 现在所有有液体的管格。
    pub fn fluid_marks(&self) -> Vec<FluidMark> {
        let arr = |p: BlockPos| [p.x, p.y, p.z];
        self.industry
            .fluid_pipes
            .flow_places()
            .into_iter()
            .map(|p| FluidMark {
                cell: arr(p.cell),
                from: p.from.map(arr),
                to: p.to.map(arr),
                color: self
                    .industry
                    .fluid_key(p.fluid)
                    .map_or(0xd9d9d9, fluid_color),
                flowing: p.flowing,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_and_steam_keep_their_own_colours() {
        assert_eq!(fluid_color("water"), 0x5cc8ff);
        assert_eq!(fluid_color("boiling_water"), 0x5cc8ff);
        assert_ne!(fluid_color("steam"), fluid_color("water"));
        assert_eq!(fluid_color("brine"), item_color("brine"));
    }
}
