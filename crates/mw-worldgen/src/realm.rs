//! 主世界地下的六座相连矿厅。每厅在一个区块内，沿东西方向留出贯通走廊。
use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use mw_world::{Coord, AIR};

/// 从西到东六厅。只保护厅内，厅外既有建筑不受影响。
pub fn zone([x, y, z]: [Coord; 3]) -> Option<u8> {
    if !(768..864).contains(&x) || !(24..=29).contains(&y) || !(3..=13).contains(&z) {
        return None;
    }
    Some(((x - 768) / 16 + 1) as u8)
}

pub(crate) struct Realm;

impl Stage for Realm {
    fn name(&self) -> &'static str {
        "realm"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy != 16 || oz != 0 {
            return;
        }
        let Some(n) = zone([ox, 24, 8]) else { return };
        let outer = &ctx.palette.outer;
        let ground = outer.block(&format!("realm_ground_{n}")).unwrap();
        let specialty = outer.block(&format!("specialty_realm_{n}")).unwrap();
        let lamp = outer.block("realm_gate_core").unwrap();
        let frame = outer.block("realm_gate_frame").unwrap();
        for dx in 0..SIZE {
            for z in 3..=13 {
                for y in 24..=29 {
                    let block = match (dx, y, z) {
                        (8, 25, 5) => lamp,
                        (2 | 13, 25..=27, 6 | 10) | (2 | 13, 28, 6..=10) => frame,
                        (4..=11, 25, 11 | 12) => specialty,
                        (_, 24 | 29, _) | (_, _, 3 | 13) => ground,
                        _ => AIR,
                    };
                    chunk.set(ox + dx, y, z, block);
                }
            }
        }
    }
}
