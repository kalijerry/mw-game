//! 从 `dirty_fluid_tests` 拆出：`fluid_new_enqueue_matches_unfiltered_enqueue_under_random_edits`、`fluid_unload_cleans_due_without_notifying_neighbors_and_step_skips_unloaded_before_budget`。

use super::*;

#[test]
fn fluid_new_enqueue_matches_unfiltered_enqueue_under_random_edits() {
    let (reg, water) = setup();
    let src = reg.fluid_block(water, 8).unwrap();
    let (mut w_new, mut w_ref) = (base_world(), base_world());
    let (mut sim_new, mut sim_ref) = (FluidSim::new(), FluidSim::new());
    let chunks: Vec<ChunkPos> = w_ref.loaded().collect();
    let (mut rng, mut now) = (Rng(0xF101_D510_1076_0001), 0u64);
    for _ in 0..80 {
        let (x, y) = ((rng.next() % 14) as i32 - 3, (rng.next() % 4) as i32);
        let p = BlockPos::new(coord(x), coord(y), coord((rng.next() % 14) as i32 - 3));
        let id = [AIR, STONE, src, src][(rng.next() % 4) as usize];
        w_new.set_block_with(p, id, &reg);
        w_ref.set_block(p, id);
        let ev_new = w_new.drain_events();
        let _ = w_ref.drain_events();
        sim_new.process_events(&w_new, &reg, &ev_new, now);
        for &cp in &chunks {
            sim_ref.notify_chunk(&w_ref, &reg, cp, now);
        }
        let mut t2 = now;
        run_to_settle(&mut w_new, &mut sim_new, &reg, &mut now, 6);
        run_to_settle(&mut w_ref, &mut sim_ref, &reg, &mut t2, 6);
    }
    let mut t2 = now;
    run_to_settle(&mut w_new, &mut sim_new, &reg, &mut now, 200);
    run_to_settle(&mut w_ref, &mut sim_ref, &reg, &mut t2, 200);
    let mut seen: BTreeSet<ChunkPos> = w_ref.loaded().collect();
    seen.extend(w_new.loaded());
    for cp in seen {
        for i in 0..CHUNK_VOLUME {
            let lp = LocalPos::from_index(i);
            let a = w_new.chunk(cp).unwrap().get(lp);
            let b = w_ref.chunk(cp).unwrap().get(lp);
            assert_eq!(a, b, "chunk {cp:?} local {lp:?}");
        }
    }
}

#[test]
fn fluid_unload_cleans_due_without_notifying_neighbors_and_step_skips_unloaded_before_budget() {
    let (reg, water) = setup();
    let src = reg.fluid_block(water, 8).unwrap();
    let mut w = base_world();
    let mut sim = FluidSim::new();

    // 在 (0, 0, 0) 边界 x=15 放水源，并在 (1, 0, 0) 放水源产生待更新项。
    w.set_block_with(BlockPos::new(15, 0, 5), src, &reg);
    w.set_block_with(BlockPos::new(16, 0, 5), src, &reg);
    w.set_block_with(BlockPos::new(18, 0, 5), src, &reg);
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 0);
    let pending_before = sim.pending();
    assert!(pending_before > 0);

    // 卸载 (1, 0, 0)：批量清理其 due 项，不通知邻区块 (0, 0, 0)。
    w.remove_chunk(ChunkPos::new(1, 0, 0));
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 1);
    assert!(sim.pending() < pending_before);
    // 边界水源保留不变。
    assert_eq!(w.block(BlockPos::new(15, 0, 5)), Some(src));

    // 若直接移除区块但未调用 process_events，step 应先跳过已卸载项再计入 budget。
    let mut w2 = base_world();
    let mut sim2 = FluidSim::new();
    w2.set_block_with(BlockPos::new(17, 0, 5), src, &reg);
    w2.set_block_with(BlockPos::new(2, 0, 5), src, &reg);
    let ev2 = w2.drain_events();
    sim2.process_events(&w2, &reg, &ev2, 0);
    w2.remove_chunk(ChunkPos::new(1, 0, 0));
    // budget=1 必须先跳过已卸载区块的到期项，并立即推进 1 个已加载区块的变更格。
    let changed = sim2.step(&mut w2, &reg, 100, 1);
    assert_eq!(changed, 1);
    for t in 101..140 {
        sim2.step(&mut w2, &reg, t, 1);
    }
    assert!(fluid_at(&w2, &reg, BlockPos::new(3, 0, 5)).is_some());
    // 同批先卸载再重载时保留新排入项。
    let cp = ChunkPos::new(1, 0, 0);
    let mut w3 = base_world();
    let mut sim3 = FluidSim::new();
    let saved = w3.remove_chunk(cp).unwrap();
    w3.insert_chunk(cp, saved);
    w3.set_block_with(BlockPos::new(17, 0, 5), src, &reg);
    let ev3 = w3.drain_events();
    sim3.process_events(&w3, &reg, &ev3, 0);
    assert!(sim3.pending() > 0);
}
