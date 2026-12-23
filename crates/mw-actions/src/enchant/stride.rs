//! 踏霜与踏岩：脚下一层的流体暂时凝结，单机与服务端共用。

use mw_enchant::stride_offsets;
use mw_world::{Coord, FluidClass};

/// 脚在 `feet` 时应凝结的格与原来的流体种类。
pub fn stride_cells(
    feet: [Coord; 3],
    frost: u8,
    magma: u8,
    fluid: impl Fn([Coord; 3]) -> Option<FluidClass>,
) -> Vec<([Coord; 3], FluidClass)> {
    let mut out = Vec::new();
    for (radius, class) in [(frost, FluidClass::Water), (magma, FluidClass::Lava)] {
        for d in stride_offsets(radius) {
            let at = std::array::from_fn(|i| feet[i] + Coord::from(d[i]));
            if fluid(at) == Some(class) {
                out.push((at, class));
            }
        }
    }
    out
}

/// 该流体凝结成的方块名，按优先次序取第一个登记过的。
pub fn stride_blocks(class: FluidClass) -> &'static [&'static str] {
    match class {
        FluidClass::Water => &["base:ice"],
        _ => &["base:basalt", "base:stone"],
    }
}
