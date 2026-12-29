//! 带序号自写跳过、原位写入与 `has_chest` 快路径必须与逐箱全量核对完全一致。

mod fixture;

use fixture::{arr, pipe_op, server_op, Full, Op, Side};
use mw_factory_host::ChestSync;
use mw_logistics::Stack;
use mw_mod_logistics::site::ChestAccess;
use mw_world::{BlockPos, BlockRegistry, Coord, Registry};

const PLACES: i32 = 12;

fn reg() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    reg
}

#[test]
fn self_written_clean_chest_is_skipped_on_next_round() {
    let reg = reg();
    let chest = reg.lookup("base:chest").unwrap();
    let mut side = Side::new(&reg);
    let pos = BlockPos::new(1, 2, 3);
    side.world.set_block(pos, chest);
    side.server.chests.insert(arr(pos), vec![None; 27]);
    let handle = side.cache.chest_endpoint(&side.world, pos).unwrap().1;
    let mut sync = ChestSync::default();
    sync.note_source_stamped(Some(side.server.take_stamped()));
    sync.clear_removed(&side.cache, &side.server);
    sync.refresh(&side.cache, &side.server);
    assert_eq!(handle.write().unwrap().give(Stack { item: 5, count: 4 }), 4);
    assert!(sync.write_back(&side.cache, &mut side.server).touched);

    // 下一轮只有自写序号，不读槽位也不查存在性。
    side.server.slots_reads.set(0);
    side.server.has_reads.set(0);
    sync.note_source_stamped(Some(side.server.take_stamped()));
    sync.clear_removed(&side.cache, &side.server);
    sync.refresh(&side.cache, &side.server);
    assert_eq!(side.server.slots_reads.get(), 0);
    assert_eq!(side.server.has_reads.get(), 0);

    // 服务端随后拆箱，序号递增后必须立刻清空句柄。
    side.server.chests.remove(&arr(pos));
    side.server.mark(arr(pos));
    sync.note_source_stamped(Some(side.server.take_stamped()));
    sync.clear_removed(&side.cache, &side.server);
    assert_eq!(side.server.has_reads.get(), 1);
    assert_eq!(side.server.slots_reads.get(), 0);
    assert_eq!(handle.read().unwrap().held(5), Some(0));
}

#[test]
fn stamped_sync_matches_full_scan_across_random_histories() {
    let reg = reg();
    let chest = reg.lookup("base:chest").unwrap();
    for seed in 1..=60u64 {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = move |n: u64| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 20) % n
        };
        let (mut old, mut new) = (Side::new(&reg), Side::new(&reg));
        let (mut full, mut sync) = (Full::default(), ChestSync::default());
        for step in 0..160 {
            let mut ops = |kinds: u64, most: u64| -> Vec<Op> {
                (0..roll(most))
                    .map(|_| {
                        let p = BlockPos::new(roll(PLACES as u64) as Coord, 1, 1);
                        (roll(kinds), p, roll(1 << 20), roll(1 << 20))
                    })
                    .collect()
            };
            let (server, early, late) = (ops(10, 4), ops(6, 3), ops(6, 5));
            let known = roll(15) > 0;
            for side in [&mut old, &mut new] {
                server.iter().for_each(|&op| server_op(side, chest, op));
            }
            full.clear_removed(&old.cache, &old.server);
            old.server.changed.clear();
            let stamped = new.server.take_stamped();
            sync.note_source_stamped(known.then_some(stamped));
            sync.clear_removed(&new.cache, &new.server);
            assert_eq!(old.contents(), new.contents(), "s={seed} t={step} clear");
            for side in [&mut old, &mut new] {
                let events = side.world.drain_events();
                side.cache.on_events(&side.world, &events);
                early.iter().for_each(|&op| pipe_op(side, op));
            }
            full.refresh(&old.cache, &old.server);
            sync.refresh(&new.cache, &new.server);
            assert_eq!(old.contents(), new.contents(), "s={seed} t={step} refresh");
            for side in [&mut old, &mut new] {
                late.iter().for_each(|&op| pipe_op(side, op));
            }
            let want = full.write_back(&old.cache, &mut old.server);
            let got = sync.write_back(&new.cache, &mut new.server);
            assert_eq!(want, got, "s={seed} t={step} wb");
            assert_eq!(old.server.chests, new.server.chests);
            assert_eq!(old.server.writes, new.server.writes);
            assert_eq!(old.contents(), new.contents());
        }
    }
}
