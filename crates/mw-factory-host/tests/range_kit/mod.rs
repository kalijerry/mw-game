//! 发射场测试台架：搭好四件、接好电，往货格里投东西。

#![allow(dead_code)]

use crate::hall_kit::Hall;
use mw_factory_host::RocketAct;
use mw_mod_launch::{Phase, SiteStall};
use mw_save::DirStore;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, AIR, CHUNK_SIZE};

pub const PAD: BlockPos = BlockPos::new(60, 8, 30);
pub const TOWER: BlockPos = BlockPos::new(60, 8, 50);
pub const DOCK: BlockPos = BlockPos::new(20, 8, 30);
pub const DESK: BlockPos = BlockPos::new(40, 8, 60);

pub struct Range(pub Hall);

impl Range {
    pub fn open(store: Option<&mut DirStore>) -> Self {
        let mut hall = Hall::open(store);
        let span = 100 / coord(CHUNK_SIZE) + 2;
        for x in -1..=span {
            for (y, z) in (-1..4).flat_map(|y| (-1..=span).map(move |z| (y, z))) {
                hall.world
                    .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
        Self(hall)
    }

    pub fn built() -> Self {
        let mut r = Self::open(None);
        let site = [
            (PAD, "launch_pad_t6"),
            (TOWER, "launch_tower_t6"),
            (DOCK, "crawler_dock_t6"),
            (DESK, "launch_desk_t6"),
        ];
        for (at, block) in site {
            r.0.put(at, block);
        }
        // 控制台五格宽，线缆贴在它右边；加注和倒计时用电多，一台电源带不动。
        let cable = DESK.offset([3, 0, 0]);
        r.0.put(cable, "cable_t6");
        for side in [[1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]] {
            r.0.put(cable.offset(side), "creative_source");
        }
        r.0.run(100);
        r
    }

    pub fn give(&mut self, at: BlockPos, key: &str, n: u32) {
        let item = self.0.item(key);
        let put = |m: &mut mw_machine::Machine| m.input.insert(item, n);
        assert_eq!(self.0.state.industry.with_machine(at, put), Some(n));
    }

    pub fn stall(&self) -> Option<SiteStall> {
        self.0.state.launch_view(PAD).unwrap().stall
    }

    pub fn phase(&self) -> Phase {
        self.0.state.launch_view(PAD).unwrap().state.phase
    }

    pub fn acts(&self) -> Vec<RocketAct> {
        let marks = self.0.state.rocket_marks([PAD.x, PAD.y, PAD.z], 64);
        marks.iter().map(|m| m.act).collect()
    }
}
