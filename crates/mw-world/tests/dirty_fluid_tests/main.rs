//! PR 1 对照测试：`set_block_with` 精确标光脏与 `FluidSim` 无损过滤、批量卸载清理。

use std::collections::BTreeSet;

use mw_world::*;
mod fluid_new_enqueue_matches_unfiltered_enqueue_under_random_edits_ops;

const STONE: BlockId = BlockId(1);
const COBBLE: BlockId = BlockId(2);
const GLASS: BlockId = BlockId(3);
const GLOW: BlockId = BlockId(4);
const GLOW_ALT: BlockId = BlockId(5);

fn setup() -> (Registry, u8) {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid("base:cobble", 2)).unwrap();
    let mut glass = BlockDef::solid("base:glass", 3);
    (glass.opaque, glass.translucent) = (false, true);
    reg.register(glass).unwrap();
    let mut glow = BlockDef::solid("base:glow", 4);
    glow.emission = 14;
    reg.register(glow).unwrap();
    let mut glow_alt = BlockDef::solid("base:glow_alt", 5);
    glow_alt.emission = 14;
    reg.register(glow_alt).unwrap();
    let water = reg
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    (reg, water)
}

fn base_world() -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            w.insert_chunk(ChunkPos::new(x, -1, z), Chunk::filled(STONE));
            w.insert_chunk(ChunkPos::new(x, 0, z), Chunk::default());
            w.insert_chunk(ChunkPos::new(x, 1, z), Chunk::default());
        }
    }
    w
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

#[test]
fn set_block_with_only_dirties_when_optical_props_change() {
    let (reg, water) = setup();
    let mut w = base_world();
    FloodLight.update(&mut w, &reg);
    let pos = BlockPos::new(4, 2, 4);
    let cp = pos.chunk();

    // 不透明实心换成另一不透明实心：不标光脏，不递增修订号，但仍标网格脏并记录修改。
    w.set_block_with(pos, STONE, &reg);
    w.take_light_dirty();
    w.take_dirty();
    w.take_modified();
    let rev0 = w.light_revision(cp);
    w.set_block_with(pos, COBBLE, &reg);
    assert!(!w.light_dirty(cp));
    assert_eq!(w.light_revision(cp), rev0);
    assert!(w.is_modified(cp));
    assert!(w.take_dirty().contains(&cp));

    // 水的两种液位光学属性均为 (false, 0, 1)：互换不标光脏、不递增修订号。
    let w8 = reg.fluid_block(water, 8).unwrap();
    let w6 = reg.fluid_block(water, 6).unwrap();
    w.set_block_with(pos, w8, &reg);
    assert!(w.light_dirty(cp));
    w.take_light_dirty();
    let rev_w = w.light_revision(cp);
    w.set_block_with(pos, w6, &reg);
    assert!(!w.light_dirty(cp));
    assert_eq!(w.light_revision(cp), rev_w);

    // 空气 <-> 水会改变 light_filter (0 <-> 1)，必须标光脏并递增修订号。
    w.set_block_with(pos, AIR, &reg);
    assert!(w.light_dirty(cp));
    assert!(w.light_revision(cp) > rev_w);
    w.take_light_dirty();

    // 同发光等级方块互换不标光脏。
    w.set_block_with(pos, GLOW, &reg);
    assert!(w.light_dirty(cp));
    w.take_light_dirty();
    let rev_g = w.light_revision(cp);
    w.set_block_with(pos, GLOW_ALT, &reg);
    assert!(!w.light_dirty(cp));
    assert_eq!(w.light_revision(cp), rev_g);
}

#[test]
fn set_block_with_matches_conservative_light_under_random_edits() {
    let (reg, water) = setup();
    let water_src = reg.fluid_block(water, 8).unwrap();
    let palette = [AIR, STONE, COBBLE, GLASS, GLOW, GLOW_ALT, water_src];
    let w5 = reg.fluid_block(water, 5).unwrap();
    let w2 = reg.fluid_block(water, 2).unwrap();
    let palette = [&palette[..], &[w5, w2]].concat();

    let mut w_opt = base_world();
    let mut w_ref = base_world();
    for x in 0..8 {
        for z in 0..8 {
            w_opt.set_block_with(BlockPos::new(x, 3, z), water_src, &reg);
            w_ref.set_block(BlockPos::new(x, 3, z), water_src);
        }
    }
    w_opt.set_block_with(BlockPos::new(8, 3, 4), STONE, &reg);
    w_ref.set_block(BlockPos::new(8, 3, 4), STONE);
    FloodLight.update(&mut w_opt, &reg);
    FloodLight.update(&mut w_ref, &reg);
    let mut rng = Rng(0x1076_0001_CAFE_BABE);
    for step in 0..240 {
        let (x, y, z) = (
            (rng.next() % 20) as i32 - 4,
            (rng.next() % 10) as i32 - 2,
            (rng.next() % 20) as i32 - 4,
        );
        let p = BlockPos::new(coord(x), coord(y), coord(z));
        let id = palette[(rng.next() as usize) % palette.len()];
        w_opt.set_block_with(p, id, &reg);
        w_ref.set_block(p, id);
        if step % 16 == 15 {
            FloodLight.update(&mut w_opt, &reg);
            FloodLight.update(&mut w_ref, &reg);
            let mut chunks: Vec<_> = w_ref.loaded().collect();
            chunks.sort();
            for cp in chunks {
                let (a, b) = (w_opt.light_chunk(cp), w_ref.light_chunk(cp));
                assert_eq!(a, b, "{step} {cp:?}");
            }
        }
    }
}

#[test]
fn fluid_dry_edit_skips_enqueue_while_adjacent_and_floor_edits_flow() {
    let mut w = base_world();
    let (reg, water) = setup();
    let src = reg.fluid_block(water, 8).unwrap();
    let mut sim = FluidSim::new();
    w.set_block_with(BlockPos::new(-10, 5, -10), STONE, &reg);
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 0);
    assert_eq!(sim.pending(), 0);
    for (x, z) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
        w.set_block_with(BlockPos::new(x, 0, z), STONE, &reg);
    }
    w.set_block_with(BlockPos::new(0, 0, 0), src, &reg);
    let _ = w.drain_events();
    w.set_block_with(BlockPos::new(1, 0, 0), AIR, &reg);
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 0);
    assert!(sim.pending() > 0);
    for t in 0..100 {
        sim.step(&mut w, &reg, t, usize::MAX);
    }
    assert!(fluid_at(&w, &reg, BlockPos::new(1, 0, 0)).is_some());

    // 在两个相邻水源斜下方铺设实心垫底，必须形成无限水源。
    let mut w2 = base_world();
    let mut sim2 = FluidSim::new();
    for (x, y, id) in [(4, 0, STONE), (6, 0, STONE), (4, 1, src), (6, 1, src)] {
        w2.set_block_with(BlockPos::new(x, y, 5), id, &reg);
    }
    let _ = w2.drain_events();
    w2.set_block_with(BlockPos::new(5, 0, 5), STONE, &reg);
    let ev2 = w2.drain_events();
    sim2.process_events(&w2, &reg, &ev2, 0);
    for t in 0..100 {
        sim2.step(&mut w2, &reg, t, usize::MAX);
    }
    let lvl = fluid_at(&w2, &reg, BlockPos::new(5, 1, 5)).map(|f| f.level);
    assert_eq!(lvl, Some(FluidInfo::SOURCE));
}

fn run_to_settle(w: &mut World, sim: &mut FluidSim, reg: &Registry, now: &mut u64, ticks: usize) {
    for _ in 0..ticks {
        sim.step(w, reg, *now, usize::MAX);
        *now += 1;
    }
}
