use std::collections::BTreeMap;

use mw_world::{
    blocks_fluid_only, fluid_regen_outcome, ice_slip_drag, mud_dehydrates_to_clay,
    step_ice_item_vel, BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Coord, FluidClass,
    FluidSpec, RegenProduct, Registry, AIR, BLUE_ICE_BLOCK, BLUE_ICE_SLIP_DRAG,
    DRIPSTONE_SPIKE_BLOCK, GROUND_SLIP_DRAG, ICE_BLOCK, ICE_SLIP_DRAG, MUD_BLOCK, PACKED_ICE_BLOCK,
    PACKED_ICE_SLIP_DRAG, SOUL_BASE_BLOCKS, WATER_BLOCK,
};

struct MapWorld {
    cells: BTreeMap<BlockPos, BlockId>,
}

impl MapWorld {
    fn new() -> Self {
        Self {
            cells: BTreeMap::new(),
        }
    }

    fn set(&mut self, pos: BlockPos, id: BlockId) {
        self.cells.insert(pos, id);
    }
}

impl BlockAccess for MapWorld {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(self.cells.get(&pos).copied().unwrap_or(AIR))
    }
}

fn solid_def(name: &str) -> BlockDef {
    BlockDef {
        name: name.to_string(),
        solid: true,
        opaque: true,
        visible: true,
        textures: [0; 6],
        liquid: false,
        break_ms: 1000,
        usable: false,
        translucent: false,
        waving: false,
        emission: 0,
        emission_color: mw_world::WHITE,
        link_groups: 0,
        light_filter: 0,
        fluid: None,
        shape: mw_world::Shape::Full,
        state: None,
        falling: false,
        needs_support: false,
        stacks: false,
        finish: Default::default(),
        body: None,
        hull: None,
        harvest: None,
    }
}

struct RegenBlocks {
    reg: Registry,
    water_src: BlockId,
    lava_src: BlockId,
    lava_flow: BlockId,
    soul_soil: BlockId,
    ice: BlockId,
    packed_ice: BlockId,
    blue_ice: BlockId,
    stone: BlockId,
    mud: BlockId,
    spike: BlockId,
    sign: BlockId,
    pressure_plate: BlockId,
    fence_gate: BlockId,
    button: BlockId,
}

fn build_registry() -> RegenBlocks {
    let mut reg = Registry::new();
    let water_kind = reg
        .register_fluid(FluidSpec {
            name: WATER_BLOCK.to_string(),
            texture: 1,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .expect("register water");
    let lava_kind = reg
        .register_fluid(FluidSpec {
            name: "base:lava".to_string(),
            texture: 2,
            class: FluidClass::Lava,
            max_flow: 4,
            tick_interval: 20,
            infinite: false,
            translucent: false,
            emission: 15,
            light_filter: 0,
        })
        .expect("register lava");
    let mut add = |name: &str| reg.register(solid_def(name)).expect(name);
    let soul_soil = add(SOUL_BASE_BLOCKS[0]);
    let ice = add(ICE_BLOCK);
    let packed_ice = add(PACKED_ICE_BLOCK);
    let blue_ice = add(BLUE_ICE_BLOCK);
    let stone = add("base:stone");
    let mud = add(MUD_BLOCK);
    let spike = add(DRIPSTONE_SPIKE_BLOCK);
    let sign = add("base:oak_sign");
    let pressure_plate = add("base:stone_pressure_plate");
    let fence_gate = add("base:oak_fence_gate");
    let button = add("base:oak_button");
    RegenBlocks {
        water_src: reg.fluid_block(water_kind, 8).expect("water src"),
        lava_src: reg.fluid_block(lava_kind, 8).expect("lava src"),
        lava_flow: reg.fluid_block(lava_kind, 3).expect("lava flow"),
        reg,
        soul_soil,
        ice,
        packed_ice,
        blue_ice,
        stone,
        mud,
        spike,
        sign,
        pressure_plate,
        fence_gate,
        button,
    }
}

#[test]
fn ice_slip_and_fluid_only_blockers() {
    let b = build_registry();
    assert_eq!(ice_slip_drag(&b.reg, b.stone), GROUND_SLIP_DRAG);
    assert_eq!(ice_slip_drag(&b.reg, b.ice), ICE_SLIP_DRAG);
    assert_eq!(ice_slip_drag(&b.reg, b.packed_ice), PACKED_ICE_SLIP_DRAG);
    assert_eq!(ice_slip_drag(&b.reg, b.blue_ice), BLUE_ICE_SLIP_DRAG);

    assert!(blocks_fluid_only(&b.reg, b.sign));
    assert!(blocks_fluid_only(&b.reg, b.pressure_plate));
    assert!(blocks_fluid_only(&b.reg, b.fence_gate));
    assert!(blocks_fluid_only(&b.reg, b.button));
    assert!(!blocks_fluid_only(&b.reg, b.stone));

    let v_blue = step_ice_item_vel([4.0, 0.0], [1.6, 0.0], BLUE_ICE_SLIP_DRAG, 0.5);
    let v_stone = step_ice_item_vel([4.0, 0.0], [1.6, 0.0], GROUND_SLIP_DRAG, 0.5);
    assert!(v_blue[0] > 3.9 && v_blue[0] > v_stone[0]);

    let pushed = step_ice_item_vel([0.0, 0.0], [1.6, 0.0], BLUE_ICE_SLIP_DRAG, 0.1);
    assert!(pushed[0] > 0.0);
    let coast = step_ice_item_vel([2.0, 0.0], [0.0, 0.0], ICE_SLIP_DRAG, 0.1);
    assert!(coast[0] > 1.9 && coast[0] < 2.0);
}

#[test]
fn regenerable_block_reactions_and_mud_dehydration() {
    let b = build_registry();
    let mut world = MapWorld::new();

    let p_obs = BlockPos::new(0, 10, 0);
    world.set(p_obs, b.lava_src);
    world.set(BlockPos::new(1, 10, 0), b.water_src);
    assert_eq!(
        fluid_regen_outcome(&world, &b.reg, p_obs),
        Some(RegenProduct::Obsidian)
    );

    let p_cob = BlockPos::new(10, 10, 0);
    world.set(p_cob, b.lava_flow);
    world.set(BlockPos::new(11, 10, 0), b.water_src);
    assert_eq!(
        fluid_regen_outcome(&world, &b.reg, p_cob),
        Some(RegenProduct::Cobblestone)
    );

    let p_st = BlockPos::new(20, 10, 0);
    world.set(p_st, b.lava_flow);
    world.set(BlockPos::new(20, 9, 0), b.water_src);
    assert_eq!(
        fluid_regen_outcome(&world, &b.reg, p_st),
        Some(RegenProduct::Stone)
    );

    let p_bas = BlockPos::new(30, 10, 0);
    world.set(p_bas, b.lava_flow);
    world.set(BlockPos::new(30, 9, 0), b.soul_soil);
    world.set(BlockPos::new(31, 10, 0), b.blue_ice);
    assert_eq!(
        fluid_regen_outcome(&world, &b.reg, p_bas),
        Some(RegenProduct::Basalt)
    );

    let p_ice = BlockPos::new(40, 10, 0);
    world.set(p_ice, b.water_src);
    world.set(BlockPos::new(41, 10, 0), b.blue_ice);
    assert_eq!(
        fluid_regen_outcome(&world, &b.reg, p_ice),
        Some(RegenProduct::BrittleIce)
    );

    let p_mud = BlockPos::new(50, 10, 0);
    world.set(p_mud, b.mud);
    world.set(BlockPos::new(50, 9, 0), b.stone);
    assert!(!mud_dehydrates_to_clay(&world, &b.reg, p_mud));
    world.set(BlockPos::new(50, 8, 0), b.spike);
    assert!(mud_dehydrates_to_clay(&world, &b.reg, p_mud));
    assert!(!mud_dehydrates_to_clay(
        &world,
        &b.reg,
        BlockPos::new(0, Coord::MIN, 0)
    ));
}
