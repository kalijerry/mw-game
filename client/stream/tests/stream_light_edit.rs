//! 编辑后的光照：1/2/4 个工作线程下，稳定后的光照都与整区洪泛从头算出的结果逐格一致。
mod common;
use common::{settle, streamer, Shown};
use mw_coord::Coord;
use mw_world::{BlockPos, FloodLight, LightEngine, Registry, World, AIR};
use mw_worldgen::Palette;

const START: BlockPos = BlockPos::new(8, 70, 8);

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn edited_light_equals_full_flood_for_every_thread_count() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let blocks = [palette.stone, AIR, palette.water, palette.dirt, AIR];
    for threads in [1, 2, 4] {
        let mut s = streamer(9, threads, 2, 2);
        s.set_light_wakeups(true);
        let mut shown = Shown::default();
        settle(&mut s, START, &mut shown);
        let mut rng = 0x2545_F491_4F6C_DD1D_u64;
        for round in 0..4 {
            for _ in 0..16 {
                let r = next(&mut rng);
                let p = BlockPos::new(
                    START.x + (r % 40) as Coord - 20,
                    START.y + ((r >> 8) % 20) as Coord - 14,
                    START.z + ((r >> 16) % 40) as Coord - 20,
                );
                let id = blocks[(r >> 24) as usize % blocks.len()];
                s.world_mut().set_block_with(p, id, &reg);
            }
            settle(&mut s, START, &mut shown);
            assert_eq!(s.light_work().parked, 0);
            let mut reference = World::new();
            let mut order: Vec<_> = s.world().loaded().collect();
            order.sort();
            for p in &order {
                reference.insert_chunk(*p, s.world().chunk(*p).unwrap().clone());
            }
            FloodLight.update(&mut reference, &reg);
            for p in order {
                assert!(
                    s.world().light_chunk(p) == reference.light_chunk(p),
                    "light differs at {p:?} (threads={threads}, round={round})"
                );
            }
        }
    }
}

/// 新的光照快照已送到后台，结果收取前又改动同一处。第一份快照必须整份作废。
#[test]
fn obsolete_flood_does_not_report_the_sky_ready() {
    use mw_world::{Chunk, ChunkPos, LocalPos};

    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let mut s = streamer(9, 1, 2, 2);
    s.set_light_wakeups(true);
    let at = ChunkPos::new(0, 0, 0);
    let above = at.offset([1, 1, 1]);
    let mut mixed = Chunk::default();
    mixed.set(LocalPos::new(1, 1, 1), palette.stone);
    for p in s.target_chunks(at.origin()) {
        s.insert_remote(p, Chunk::default());
    }
    // 只排这两个，中心块先等斜上方，斜上方在下一帧收结果之前又被编辑。
    let mut shown = Shown::default();
    settle(&mut s, at.origin(), &mut shown);
    for p in [at, above] {
        s.insert_remote(p, mixed.clone());
    }
    s.update(at.origin());
    assert_eq!(s.stats().lighting, 1);
    assert_eq!(s.light_work().parked, 1);
    s.world_mut().set_block(above.origin(), palette.stone);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while s.timings().worker_jobs[1] == 0 {
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    s.update(at.origin());
    assert_eq!(s.light_work().woken, 0);
    assert!(!s.world().light_settled(above));
    settle(&mut s, at.origin(), &mut shown);
    assert!(s.world().light_settled(above) && s.world().light_settled(at));
    assert_eq!(s.light_work().parked, 0);
}
