//! 筛分台：没接传动时不会自己筛，右键一下筛一段；水车带着它时自己筛。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use power_support::{at, blocks};

fn built(reg: &Registry, placed: &[(BlockPos, &str)]) -> Industry {
    let mut ind = Industry::new(reg).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    for &(pos, name) in placed {
        w.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    ind
}

fn load(ind: &mut Industry, pos: BlockPos, n: u32) {
    let gravel = ind.items().id("gravel").unwrap();
    ind.with_machine(pos, |m| m.input.insert(gravel.0, n))
        .unwrap();
    for _ in 0..100 {
        ind.tick(0.1);
    }
}

fn sand(ind: &Industry, pos: BlockPos) -> u32 {
    let id = ind.items().id("sand").unwrap().0;
    ind.read_machine(pos, |m| m.output.count(id)).unwrap()
}

#[test]
fn an_undriven_sieve_sifts_only_when_turned_by_hand() {
    let reg = blocks();
    let pos = at(2);
    let mut ind = built(&reg, &[(pos, "base:sieve")]);
    assert!(!ind.usable(pos), "没料时右键照常开窗");
    load(&mut ind, pos, 8);
    assert_eq!(sand(&ind, pos), 0, "没人手筛就不出东西");
    assert!(ind.use_block(pos));
    assert_eq!(sand(&ind, pos), 0, "一批要筛两下");
    ind.tick(0.1);
    assert!(ind.use_block(pos));
    assert_eq!(sand(&ind, pos), 3);
    for _ in 0..2 {
        ind.tick(0.1);
        assert!(ind.use_block(pos));
    }
    ind.tick(0.1);
    assert_eq!(sand(&ind, pos), 6);
    assert!(!ind.usable(pos), "筛完了右键照常开窗");
}

#[test]
fn a_water_wheel_sifts_on_its_own() {
    let reg = blocks();
    let pos = at(6);
    let mut placed = vec![(at(5), "base:waterwheel_t0"), (pos, "base:sieve")];
    for (x, y, z) in [
        (5, 2, 1),
        (5, 0, 1),
        (5, 1, 0),
        (5, 1, 2),
        (4, 2, 1),
        (6, 2, 1),
    ] {
        placed.push((BlockPos::new(x, y, z), "base:water"));
    }
    let mut ind = built(&reg, &placed);
    load(&mut ind, pos, 8);
    assert_eq!(sand(&ind, pos), 6);
    assert!(!ind.usable(pos), "带着传动时右键开窗");
}
