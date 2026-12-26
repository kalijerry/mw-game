//! 流体接触反应回归测试（从 `fluid.rs` 拆分以保持单文件不超过 300 行）。

use super::*;
use crate::tests::Host;
use mw_world::{BlockDef, Coord, FluidClass, FluidSpec};

fn lava_host(off: Coord) -> (Host, BlockId, BlockId, BlockId, BlockId) {
    let mut h = Host::at(off);
    let glass = h
        .reg
        .register(BlockDef::solid("base:volcanic_glass", 20))
        .unwrap();
    let basalt = h
        .reg
        .register(BlockDef::solid("base:cooled_basalt", 21))
        .unwrap();
    let lava = h
        .reg
        .register_fluid(FluidSpec {
            name: "base:lava".into(),
            texture: 22,
            class: FluidClass::Lava,
            max_flow: 3,
            tick_interval: 30,
            infinite: false,
            translucent: false,
            emission: 15,
            light_filter: 0,
        })
        .unwrap();
    h.reg
        .set_fluid_contact(lava, h.water, glass, basalt)
        .unwrap();
    let src = h.reg.fluid_block(lava, FluidInfo::SOURCE).unwrap();
    let flow = h.reg.fluid_block(lava, 2).unwrap();
    (h, src, flow, glass, basalt)
}

#[test]
fn contact_cools_source_flow_and_top_face_deterministically() {
    let off: Coord = 1_000_000_000_000;
    let (mut h, lava_src, lava_flow, glass, basalt) = lava_host(off);
    let water = h.source();
    let cases = [
        ([off + 2, 0, off], [off + 3, 0, off], lava_src, glass),
        ([off + 6, 0, off], [off + 7, 0, off], lava_flow, basalt),
        (
            [off + 2, 0, off + 4],
            [off + 2, 1, off + 4],
            lava_src,
            glass,
        ),
        (
            [off + 6, 0, off + 4],
            [off + 6, 1, off + 4],
            lava_flow,
            basalt,
        ),
    ];
    for (lava_pos, water_pos, lava_id, expected) in cases {
        h.put(lava_pos, lava_id);
        h.put(water_pos, water);
        let cells = Cells::new(&h);
        assert_eq!(next_state(&cells, bp(lava_pos)), Some(expected));
    }
}
