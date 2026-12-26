//! 密闭室内反复开关灯。逐次计数实际网格任务，再用同一份世界强制重建作对照。
mod common;
use common::{key_parts, settle, Shown};
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{
    BlockDef, BlockId, Chunk, ChunkPos, ChunkSource, FaceCullMesher, LocalPos, Registry, AIR,
};
use std::sync::Arc;
use std::time::Instant;

struct Rooms(BlockId);

impl ChunkSource for Rooms {
    fn generate(&self, _: ChunkPos) -> Chunk {
        let mut room = Chunk::filled(self.0);
        for y in 4..12 {
            for z in 4..12 {
                for x in 4..12 {
                    room.set(LocalPos::new(x, y, z), AIR);
                }
            }
        }
        room
    }
}

#[test]
fn sealed_room_only_rebuilds_itself() {
    let mut registry = Registry::new();
    let wall = registry.register(BlockDef::solid("base:wall", 1)).unwrap();
    let mut lamp = BlockDef::solid("base:lamp", 2);
    lamp.emission = 15;
    let lamp = registry.register(lamp).unwrap();
    // 注册表支持彩灯，但整个场景只放了白灯。
    let mut unused = BlockDef::solid("base:unused", 3);
    unused.emission = 14;
    unused.emission_color = [255, 0, 0];
    registry.register(unused).unwrap();
    let mut s = ChunkStreamer::new(
        Arc::new(Rooms(wall)),
        Arc::new(registry),
        Arc::new(FaceCullMesher),
        StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 2,
            ..Default::default()
        },
    );
    let c = ChunkPos::new(-8, 1, 9);
    let at = c.origin().offset([8, 8, 8]);
    let around: Vec<_> = c.neighbors26().into_iter().chain([c]).collect();
    let mut shown = Shown::default();
    settle(&mut s, at, &mut shown);
    assert!(around.iter().all(|&p| s.world().is_loaded(p)));
    // 先让每个网格都取一次精确光；避免把首轮估光修正算进开关灯的成本。
    s.remesh(around.iter().copied());
    settle(&mut s, at, &mut shown);
    for id in [lamp, AIR, lamp, AIR] {
        let start = Instant::now();
        let jobs = s.timings().worker_jobs[2];
        s.world_mut().set_block(at, id).unwrap();
        settle(&mut s, at, &mut shown);
        let count = s.timings().worker_jobs[2] - jobs;
        eprintln!(
            "室内灯 {id:?} 网格任务 {count} 含轮询 {:?}",
            start.elapsed()
        );
        assert_eq!(count, 1);
        let before = std::mem::take(&mut shown.meshes);
        s.remesh(around.iter().copied());
        settle(&mut s, at, &mut shown);
        for p in &around {
            let key = [p.x, p.y, p.z];
            assert_eq!(key_parts(&before[&key]), key_parts(&shown.meshes[&key]));
        }
    }
}
