//! 整段扇区件走大件运输：料和车进发运场，件沿路运到就位座。

use super::*;
use mw_factory_host::JOBS;
use mw_world::{coord, CHUNK_SIZE};

const YARD: BlockPos = BlockPos::new(8, 8, 8);
const PAD: BlockPos = BlockPos::new(29, 8, 8);

/// 一条五格宽的路（扇区件宽五格），下面垫实；就位座南北各一台重型吊机，承力段要两台抬。
fn road() -> Rig {
    let mut r = Rig::open(None);
    let far = PAD.x / coord(CHUNK_SIZE) + 2;
    for x in -1..=far {
        for (y, z) in (0..3).flat_map(|y| (-1..3).map(move |z| (y, z))) {
            r.world
                .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
    }
    for x in YARD.x + 1..PAD.x {
        for z in -2..3 {
            r.put(BlockPos::new(x, 8, 8 + z), "haul_road");
            r.put(BlockPos::new(x, 7, 8 + z), "haul_jig");
        }
    }
    r.put(YARD, "haul_yard");
    r.put(PAD, "haul_pad");
    for z in [-6, 6] {
        r.put(PAD.offset([0, 0, z]), "haul_crane_heavy");
    }
    r.flush(false);
    r
}

#[test]
fn every_whole_sector_fits_the_yard_and_reaches_the_pad() {
    let whole = JOBS.iter().enumerate();
    let whole: Vec<_> = whole.filter(|(_, j)| j.key.starts_with("warp_")).collect();
    assert_eq!(whole.len(), 3);
    for (at, job) in whole {
        let mut r = road();
        assert!(r.state.set_haul_job(YARD, u8::try_from(at).unwrap()));
        for &(key, n) in job.inputs.iter().chain([&("haul_flatbed_heavy", 1)]) {
            let id = r.state.industry.items().id(key).unwrap().0;
            let put = |m: &mut Machine| m.input.insert(id, n);
            let got = r.state.industry.with_machine(YARD, put);
            assert_eq!(got, Some(n), "{} {key}", job.key);
        }
        r.run(200_000);
        let id = r.state.industry.items().id(job.output.0).unwrap().0;
        let got = r
            .state
            .industry
            .read_machine(PAD, |m| m.output.count(id))
            .unwrap();
        let stall = r.state.haul_view(YARD).unwrap().stall;
        assert_eq!(got, job.output.1, "{}: {stall:?}", job.key);
    }
}
