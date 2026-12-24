//! 井泵：同样长的游戏时间，不管宿主分多长的步推进，抽出的水一样多。
//! 长步出现在停放维度追赶和崩溃重放里，抽水周期要按每批开工的时刻算，不能按步末算。

mod unload_rig;

use mw_factory_host::FactoryState;
use mw_fluidfield::FieldMap;
use mw_mod_logistics::site::Containers;
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, ChunkPos, Coord, WorldEvent};
use unload_rig::*;

/// 两分钟里够抽好几个周期。
const TOTAL_MS: u64 = 120_000;
const SEED: i64 = 1;

/// `reopen_at` 毫秒处存档、重开一次（世界和容器不变）。
fn water_after(step_ms: u64, reopen_at: Option<u64>) -> u32 {
    let reg = reg();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, SEED, None).unwrap();
    let mut chests = Containers::new(&reg, 64);
    let map = mw_worldgen::LatticeFields::new(SEED);
    let water = |x| map.field_at(x, 8).is_some_and(|f| f.fluid == "water");
    // 一段连着三格都在水田上的位置。
    let x = (0..100_000 as Coord)
        .map(|k| k * 16 + 8)
        .find(|&x| (-1..=1).all(|d| water(x + d)))
        .unwrap();
    let chunk = x.div_euclid(16);
    let mut world = empty_world(&[-1, 0, 1].map(|d| ChunkPos::new(chunk + d, 0, 0)));
    let at = |dx: Coord, y: Coord| BlockPos::new(x + dx, y, 8);
    for (pos, name) in [
        (at(-1, 1), "base:generator"),
        (at(0, 1), "base:cable"),
        (at(1, 1), "base:cable"),
        (at(0, 2), "base:water_pump_t1"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    state.on_events(&world, &events, &mut chests);
    assert!(state.industry.add_fuel(at(-1, 1), "coal", 20) > 0);
    let mut done = 0;
    while done < TOTAL_MS {
        let dt = step_ms.min(TOTAL_MS - done);
        state.advance(dt).unwrap();
        done += dt;
        if reopen_at == Some(done) {
            let chunks = [-1, 0, 1].map(|d| ChunkPos::new(chunk + d, 0, 0));
            state = reopen(&reg, &world, &chunks, &mut chests, state, done);
        }
    }
    let water = |m: &mut mw_machine::Machine| m.tanks_out[0].read().unwrap().amount();
    state.industry.with_machine(at(0, 2), water).unwrap()
}

fn reopen(
    reg: &mw_world::Registry,
    world: &mw_world::World,
    chunks: &[ChunkPos],
    chests: &mut Containers,
    mut state: FactoryState,
    now: u64,
) -> FactoryState {
    let dir = std::env::temp_dir().join(format!("mw-host-well-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    drop(state);
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(reg, items, &recipes, SEED, Some(&mut store)).unwrap();
    state.align(now, &mut store).unwrap();
    let loaded: Vec<_> = chunks
        .iter()
        .copied()
        .map(WorldEvent::ChunkLoaded)
        .collect();
    state.on_events(world, &loaded, chests);
    let _ = std::fs::remove_dir_all(&dir);
    state
}

#[test]
fn reopening_mid_cycle_resumes_the_pump_from_the_same_instant() {
    let straight = water_after(50, None);
    assert!(straight > 0, "泵没出水");
    // 30 秒和 30.05 秒分别落在周期的不同相位上。
    for at in [30_000, 30_050] {
        assert_eq!(water_after(50, Some(at)), straight, "{at} 毫秒处重开");
    }
}

#[test]
fn a_long_step_pumps_as_much_as_short_ones() {
    let short = water_after(50, None);
    assert!(short > 0, "泵没出水");
    for step in [62, 1_000, 30_000, TOTAL_MS] {
        assert_eq!(water_after(step, None), short, "步长 {step}");
    }
}
