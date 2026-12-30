//! 气泡柱、强效硫块间歇泉、冰道滑移、泥巴脱水与可再生刷块接线的确定性集成测试。

use mw_mod_voxel_sim::bubble_step::{
    check_fluid_regen, check_mud_dehydration, is_fluid_blocker_only, sample_bubble_column,
    step_bubble_velocity, step_geyser, step_geyser_entity_velocity, step_ice_slide,
    step_mud_dehydration, step_regen_candidates, BubbleKind, GeyserMode, RegenProduct,
};
use mw_mod_voxel_sim::{PhysicsRead, Pos};
use mw_world::{
    BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, FluidClass,
    FluidSpec, Registry, World, BASALT_BLOCK, BLUE_ICE_BLOCK, BRITTLE_ICE_BLOCK, BUBBLE_DOWN_SPEED,
    BUBBLE_UP_SPEED, CLAY_BLOCK, COBBLESTONE_BLOCK, DENSE_SULFUR_BLOCK, DRIPSTONE_SPIKE_BLOCK,
    GEYSER_ERUPT_DURATION_MS, GEYSER_MAX_LIFT_HEIGHT, GEYSER_PERIOD_MS, ICE_BLOCK, MAGMA_BLOCK,
    MAGMA_BURN_DAMAGE, MUD_BLOCK, OBSIDIAN_BLOCK, PACKED_ICE_BLOCK, STONE_BLOCK, WATER_BLOCK,
};
use std::collections::BTreeMap;

const LAVA_BLOCK: &str = "base:lava";
const SOUL_SOIL: &str = "base:soul_soil";
const SIGN_BLOCK: &str = "base:oak_sign";
const PLATE_BLOCK: &str = "base:stone_pressure_plate";
const GATE_BLOCK: &str = "base:oak_fence_gate";
const BUTTON_BLOCK: &str = "base:stone_button";

struct MapView<'a> {
    cells: BTreeMap<Pos, BlockId>,
    reg: &'a Registry,
}

impl PhysicsRead for MapView<'_> {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.cells.get(&pos).copied()
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.reg
    }
}

struct WorldView<'a> {
    world: &'a World,
    reg: &'a Registry,
}

impl PhysicsRead for WorldView<'_> {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.world.block(BlockPos::new(pos[0], pos[1], pos[2]))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.reg
    }
}

fn test_registry() -> Registry {
    let mut reg = Registry::new();
    let solids = [
        STONE_BLOCK,
        COBBLESTONE_BLOCK,
        OBSIDIAN_BLOCK,
        BASALT_BLOCK,
        ICE_BLOCK,
        PACKED_ICE_BLOCK,
        BLUE_ICE_BLOCK,
        BRITTLE_ICE_BLOCK,
        MUD_BLOCK,
        CLAY_BLOCK,
        DRIPSTONE_SPIKE_BLOCK,
        MAGMA_BLOCK,
        DENSE_SULFUR_BLOCK,
        SOUL_SOIL,
        SIGN_BLOCK,
        PLATE_BLOCK,
        GATE_BLOCK,
        BUTTON_BLOCK,
    ];
    for name in solids {
        reg.register(BlockDef::solid(name, 1)).unwrap();
    }
    reg.register_fluid(FluidSpec {
        name: WATER_BLOCK.into(),
        texture: 2,
        class: FluidClass::Water,
        max_flow: 7,
        tick_interval: 5,
        infinite: true,
        translucent: true,
        emission: 0,
        light_filter: 1,
    })
    .unwrap();
    reg.register_fluid(FluidSpec {
        name: LAVA_BLOCK.into(),
        texture: 3,
        class: FluidClass::Lava,
        max_flow: 3,
        tick_interval: 30,
        infinite: false,
        translucent: false,
        emission: 15,
        light_filter: 0,
    })
    .unwrap();
    reg
}

#[test]
fn bubble_column_up_down_depth_burn_and_step_velocity() {
    let reg = test_registry();
    let water = reg.lookup(WATER_BLOCK).unwrap();
    let soul = reg.lookup(SOUL_SOIL).unwrap();
    let magma = reg.lookup(MAGMA_BLOCK).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());

    world.set_block(BlockPos::new(2, 1, 2), soul);
    for y in 2..=5 {
        world.set_block(BlockPos::new(2, y, 2), water);
    }
    world.set_block(BlockPos::new(6, 1, 2), magma);
    for y in 2..=4 {
        world.set_block(BlockPos::new(6, y, 2), water);
    }

    let view = WorldView {
        world: &world,
        reg: &reg,
    };

    let up = sample_bubble_column(&view, [2, 5, 2], false).unwrap();
    assert_eq!(up.kind, BubbleKind::Up);
    assert_eq!(up.depth_below, 3);
    assert!(up.contact.restores_oxygen);
    assert_eq!(up.contact.burn_damage, 0);
    assert_eq!(up.contact.target_vel_y, BUBBLE_UP_SPEED);

    let (v_up, _) = step_bubble_velocity(&view, [2, 4, 2], 0.0, false, 0.1).unwrap();
    assert!(v_up > 0.0 && v_up <= BUBBLE_UP_SPEED);

    let down_stand = sample_bubble_column(&view, [6, 3, 2], false).unwrap();
    assert_eq!(down_stand.kind, BubbleKind::Down);
    assert_eq!(down_stand.depth_below, 1);
    assert!(down_stand.contact.restores_oxygen);
    assert_eq!(down_stand.contact.burn_damage, MAGMA_BURN_DAMAGE);
    assert_eq!(down_stand.contact.target_vel_y, BUBBLE_DOWN_SPEED);

    let down_sneak = sample_bubble_column(&view, [6, 3, 2], true).unwrap();
    assert_eq!(down_sneak.contact.burn_damage, 0);

    let (v_down, _) = step_bubble_velocity(&view, [6, 3, 2], 0.0, false, 0.1).unwrap();
    assert!((BUBBLE_DOWN_SPEED..0.0).contains(&v_down));
}

#[test]
fn geyser_modes_lift_height_and_entity_step() {
    let reg = test_registry();
    let sulfur = reg.lookup(DENSE_SULFUR_BLOCK).unwrap();
    let lava = reg.lookup(LAVA_BLOCK).unwrap();
    let magma = reg.lookup(MAGMA_BLOCK).unwrap();
    let water = reg.lookup(WATER_BLOCK).unwrap();

    let base_x: mw_world::Coord = 1_000_000_000_000;
    let base_z: mw_world::Coord = -2_000_000_000_000;
    let mut cells = BTreeMap::new();

    cells.insert([base_x, 9, base_z], lava);
    cells.insert([base_x, 10, base_z], sulfur);
    for dy in 1..=4 {
        cells.insert([base_x, 10 + dy, base_z], water);
    }

    cells.insert([base_x + 4, 9, base_z], magma);
    cells.insert([base_x + 4, 10, base_z], sulfur);
    cells.insert([base_x + 4, 11, base_z], water);
    cells.insert([base_x + 4, 12, base_z], water);

    cells.insert([base_x + 8, 10, base_z], sulfur);
    cells.insert([base_x + 8, 11, base_z], water);

    let view = MapView { cells, reg: &reg };

    let cont = step_geyser(&view, [base_x, 10, base_z], GEYSER_PERIOD_MS).unwrap();
    assert_eq!(cont.state.mode, GeyserMode::Continuous);
    assert!(cont.state.erupting);
    assert_eq!(cont.state.lift_height, GEYSER_MAX_LIFT_HEIGHT);
    assert_eq!(cont.top_y, Some(30));
    assert!(!cont.emits_toxic_gas);

    let (vel, _) =
        step_geyser_entity_velocity(&view, [base_x, 10, base_z], 25, 0.0, 500, 0.1).unwrap();
    assert!(vel > 0.0);
    assert!(step_geyser_entity_velocity(&view, [base_x, 10, base_z], 31, 0.0, 500, 0.1).is_none());

    let per_on = step_geyser(&view, [base_x + 4, 10, base_z], 0).unwrap();
    assert_eq!(per_on.state.mode, GeyserMode::Periodic);
    assert!(per_on.state.erupting);
    assert_eq!(per_on.state.lift_height, 10);

    let per_off = step_geyser(&view, [base_x + 4, 10, base_z], GEYSER_ERUPT_DURATION_MS).unwrap();
    assert!(!per_off.state.erupting);
    assert_eq!(per_off.state.lift_height, 0);

    let dormant = step_geyser(&view, [base_x + 8, 10, base_z], 0).unwrap();
    assert_eq!(dormant.state.mode, GeyserMode::DormantToxic);
    assert!(!dormant.state.erupting);
    assert!(dormant.emits_toxic_gas);
}

#[test]
fn regen_products_mud_dehydration_and_deterministic_candidates() {
    let reg = test_registry();
    let water = reg.lookup(WATER_BLOCK).unwrap();
    let lava_src = reg.lookup(LAVA_BLOCK).unwrap();
    let lava_kind = reg.fluid(lava_src).unwrap().kind;
    let lava_flow = reg.fluid_block(lava_kind, 5).unwrap();
    let soul = reg.lookup(SOUL_SOIL).unwrap();
    let blue_ice = reg.lookup(BLUE_ICE_BLOCK).unwrap();
    let mud = reg.lookup(MUD_BLOCK).unwrap();
    let clay = reg.lookup(CLAY_BLOCK).unwrap();
    let spike = reg.lookup(DRIPSTONE_SPIKE_BLOCK).unwrap();

    let mut cells = BTreeMap::new();
    cells.extend([
        ([0, 10, 0], lava_src),
        ([1, 10, 0], water),
        ([10, 10, 0], lava_flow),
        ([10, 9, 0], water),
        ([20, 10, 0], lava_flow),
        ([21, 10, 0], water),
        ([30, 10, 0], lava_flow),
        ([30, 9, 0], soul),
        ([31, 10, 0], blue_ice),
        ([40, 10, 0], water),
        ([41, 10, 0], blue_ice),
        ([50, 10, 0], mud),
        ([50, 8, 0], spike),
    ]);

    let view = MapView { cells, reg: &reg };

    assert_eq!(
        check_fluid_regen(&view, [0, 10, 0]),
        Some(RegenProduct::Obsidian)
    );
    assert_eq!(
        check_fluid_regen(&view, [10, 10, 0]),
        Some(RegenProduct::Stone)
    );
    assert_eq!(
        check_fluid_regen(&view, [20, 10, 0]),
        Some(RegenProduct::Cobblestone)
    );
    assert_eq!(
        check_fluid_regen(&view, [30, 10, 0]),
        Some(RegenProduct::Basalt)
    );
    assert_eq!(
        check_fluid_regen(&view, [40, 10, 0]),
        Some(RegenProduct::BrittleIce)
    );
    assert!(check_mud_dehydration(&view, [50, 10, 0]));
    assert_eq!(
        step_mud_dehydration(&view, [50, 10, 0]),
        Some(([50, 10, 0], clay))
    );

    let forward = [[0, 10, 0], [20, 10, 0], [50, 10, 0], [50, 10, 0]];
    let reversed = [[50, 10, 0], [20, 10, 0], [0, 10, 0]];
    assert_eq!(
        step_regen_candidates(&view, &forward),
        step_regen_candidates(&view, &reversed)
    );
}

#[test]
fn ice_slide_and_fluid_only_blockers() {
    let reg = test_registry();
    let mut cells = BTreeMap::new();
    cells.extend([
        ([0, 0, 0], reg.lookup(STONE_BLOCK).unwrap()),
        ([1, 0, 0], reg.lookup(ICE_BLOCK).unwrap()),
        ([2, 0, 0], reg.lookup(PACKED_ICE_BLOCK).unwrap()),
        ([3, 0, 0], reg.lookup(BLUE_ICE_BLOCK).unwrap()),
        ([4, 1, 0], reg.lookup(SIGN_BLOCK).unwrap()),
        ([5, 1, 0], reg.lookup(PLATE_BLOCK).unwrap()),
        ([6, 1, 0], reg.lookup(GATE_BLOCK).unwrap()),
        ([7, 1, 0], reg.lookup(BUTTON_BLOCK).unwrap()),
    ]);

    let view = MapView { cells, reg: &reg };

    let v_ground = step_ice_slide(&view, [0, 0, 0], [10.0, 0.0], [0.0, 0.0], 0.1)[0];
    let v_ice = step_ice_slide(&view, [1, 0, 0], [10.0, 0.0], [0.0, 0.0], 0.1)[0];
    let v_packed = step_ice_slide(&view, [2, 0, 0], [10.0, 0.0], [0.0, 0.0], 0.1)[0];
    let v_blue = step_ice_slide(&view, [3, 0, 0], [10.0, 0.0], [0.0, 0.0], 0.1)[0];
    assert!(v_blue > v_packed && v_packed > v_ice && v_ice > v_ground);

    for x in 4..=7 {
        assert!(is_fluid_blocker_only(&view, [x, 1, 0]));
    }
    assert!(!is_fluid_blocker_only(&view, [0, 0, 0]));
}
