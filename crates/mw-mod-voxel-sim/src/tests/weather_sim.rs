//! 火焰门控、避雷针脉冲与霜冻结冰/融冰在物理域中的测试。

use crate::cells::PhysicsRead;
use crate::{decode_v1, encode_v1, FrostEnv, PhysicsState, SimWindow};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Precipitation,
    Registry, World, AIR, FIRE_BLOCK, ICE_BLOCK, ICE_MELT_LIGHT, LIGHTNING_ROD_BLOCK,
    LIGHTNING_ROD_PULSE_MS, LIGHTNING_ROD_SIGNAL, WATER_BLOCK,
};

struct WorldView<'a> {
    world: &'a World,
    reg: &'a Registry,
}

impl PhysicsRead for WorldView<'_> {
    fn block(&self, pos: [mw_world::Coord; 3]) -> Option<BlockId> {
        self.world.block(BlockPos::new(pos[0], pos[1], pos[2]))
    }

    fn registry(&self) -> &dyn BlockRegistry {
        self.reg
    }
}

fn reg() -> Registry {
    let mut reg = Registry::new();
    for n in ["base:stone", "base:planks", LIGHTNING_ROD_BLOCK, ICE_BLOCK] {
        reg.register(BlockDef::solid(n, 1)).unwrap();
    }
    let mut fire = BlockDef::solid(FIRE_BLOCK, 2);
    (fire.solid, fire.opaque) = (false, false);
    reg.register(fire).unwrap();
    reg.register_fluid(mw_world::FluidSpec {
        name: WATER_BLOCK.into(),
        texture: 3,
        class: mw_world::FluidClass::Water,
        max_flow: 7,
        tick_interval: 5,
        infinite: true,
        translucent: true,
        emission: 0,
        light_filter: 1,
    })
    .unwrap();
    reg
}

#[test]
fn do_fire_tick_gate_and_rod_pulse_work_without_breaking_v1_codec() {
    let reg = reg();
    let chunk = ChunkPos::new(0, 0, 0);
    let mut world = World::new();
    world.insert_chunk(chunk, Chunk::default());
    let stone = reg.lookup("base:stone").unwrap();
    for x in 0..16 {
        for z in 0..16 {
            world.set_block(BlockPos::new(x, 0, z), stone);
        }
    }
    world.set_block(BlockPos::new(2, 0, 2), reg.lookup("base:planks").unwrap());
    world.set_block(BlockPos::new(2, 1, 2), reg.lookup(FIRE_BLOCK).unwrap());
    world.set_block(
        BlockPos::new(6, 1, 6),
        reg.lookup(LIGHTNING_ROD_BLOCK).unwrap(),
    );
    world.set_block(BlockPos::new(9, 1, 9), reg.lookup(WATER_BLOCK).unwrap());

    let mut st = PhysicsState::new();
    assert!(st.do_fire_tick());
    st.set_do_fire_tick(false);
    let view = WorldView {
        world: &world,
        reg: &reg,
    };
    let win_long = SimWindow {
        seed: 7,
        from_ms: 0,
        to_ms: 20_000,
    };
    let win_one = SimWindow {
        seed: 7,
        from_ms: 0,
        to_ms: 1_000,
    };
    assert!(st
        .step_fire(&view, win_long, &[chunk], true, |_, _| Precipitation::Rain)
        .is_empty());

    let strikes = st.step_thunder(&view, win_one, &[chunk], true, 1);
    assert!(!strikes.is_empty());
    assert_eq!(strikes[0].rod, Some(BlockPos::new(6, 1, 6)));
    assert_eq!(st.rod_signal_at([6, 1, 6], 1_000), LIGHTNING_ROD_SIGNAL);
    assert_eq!(
        st.rod_signal_at([6, 1, 6], 1_000 + LIGHTNING_ROD_PULSE_MS),
        0
    );

    let cold = FrostEnv {
        cold: true,
        sky_exposed: true,
        block_light: 0,
    };
    let mut froze = false;
    for t in 0..64u64 {
        let win = SimWindow {
            seed: 7,
            from_ms: t * 10_000,
            to_ms: (t + 1) * 10_000,
        };
        if st
            .step_frost(&view, win, &[chunk], |_| cold)
            .iter()
            .any(|&(p, b)| p == [9, 1, 9] && b == reg.lookup(ICE_BLOCK).unwrap())
        {
            froze = true;
            break;
        }
    }
    assert!(froze);

    let warm = FrostEnv {
        cold: false,
        sky_exposed: true,
        block_light: ICE_MELT_LIGHT,
    };
    world.set_block(BlockPos::new(9, 1, 9), reg.lookup(ICE_BLOCK).unwrap());
    let view2 = WorldView {
        world: &world,
        reg: &reg,
    };
    let mut melted = false;
    for t in 0..64u64 {
        let win = SimWindow {
            seed: 7,
            from_ms: t * 10_000,
            to_ms: (t + 1) * 10_000,
        };
        if st
            .step_frost(&view2, win, &[chunk], |_| warm)
            .iter()
            .any(|&(p, b)| p == [9, 1, 9] && b == reg.lookup(WATER_BLOCK).unwrap())
        {
            melted = true;
            break;
        }
    }
    assert!(melted);

    // v1 编码保持往返兼容。
    let bytes = encode_v1(&st);
    assert_eq!(decode_v1(&bytes).unwrap().now_ms(), st.now_ms());
    let _ = AIR;
}
