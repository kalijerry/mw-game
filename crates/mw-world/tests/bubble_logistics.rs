use std::collections::BTreeMap;

use mw_world::{
    bubble_column_at, bubble_contact_effect, bubble_step_velocity, geyser_erupting,
    geyser_lift_height, geyser_state_at, BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry,
    BubbleKind, Coord, FluidClass, FluidSpec, GeyserMode, Registry, AIR, BUBBLE_DOWN_SPEED,
    BUBBLE_UP_SPEED, DENSE_SULFUR_BLOCK, GEYSER_ERUPT_DURATION_MS, GEYSER_MAX_LIFT_HEIGHT,
    GEYSER_PERIOD_MS, MAGMA_BLOCK, MAGMA_BURN_DAMAGE, MAX_BUBBLE_COLUMN_HEIGHT, SOUL_BASE_BLOCKS,
    WATER_BLOCK,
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

struct TestBlocks {
    reg: Registry,
    water_src: BlockId,
    water_flow: BlockId,
    lava_src: BlockId,
    soul_soil: BlockId,
    soul_sand: BlockId,
    magma: BlockId,
    dense_sulfur: BlockId,
}

fn build_registry() -> TestBlocks {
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
    let soul_soil = reg
        .register(solid_def(SOUL_BASE_BLOCKS[0]))
        .expect("soul_soil");
    let soul_sand = reg
        .register(solid_def(SOUL_BASE_BLOCKS[1]))
        .expect("soul_sand");
    let magma = reg.register(solid_def(MAGMA_BLOCK)).expect("magma");
    let dense_sulfur = reg
        .register(solid_def(DENSE_SULFUR_BLOCK))
        .expect("dense_sulfur");
    TestBlocks {
        water_src: reg.fluid_block(water_kind, 8).expect("water src"),
        water_flow: reg.fluid_block(water_kind, 4).expect("water flow"),
        lava_src: reg.fluid_block(lava_kind, 8).expect("lava src"),
        reg,
        soul_soil,
        soul_sand,
        magma,
        dense_sulfur,
    }
}

#[test]
fn bubble_columns_up_down_and_large_coord() {
    let b = build_registry();
    let mut world = MapWorld::new();
    let bx: Coord = 100_000_000_000;
    let bz: Coord = -200_000_000_000;
    let by: Coord = 64;

    world.set(BlockPos::new(bx, by, bz), b.soul_soil);
    for dy in 1..=4 {
        world.set(BlockPos::new(bx, by + dy, bz), b.water_src);
    }
    assert_eq!(
        bubble_column_at(&world, &b.reg, BlockPos::new(bx, by + 4, bz)),
        Some(BubbleKind::Up)
    );
    world.set(BlockPos::new(bx, by + 5, bz), b.water_flow);
    assert_eq!(
        bubble_column_at(&world, &b.reg, BlockPos::new(bx, by + 5, bz)),
        None
    );

    world.set(BlockPos::new(bx + 2, by, bz), b.magma);
    for dy in 1..=3 {
        world.set(BlockPos::new(bx + 2, by + dy, bz), b.water_src);
    }
    assert_eq!(
        bubble_column_at(&world, &b.reg, BlockPos::new(bx + 2, by + 3, bz)),
        Some(BubbleKind::Down)
    );

    world.set(BlockPos::new(bx + 4, by, bz), b.soul_sand);
    world.set(BlockPos::new(bx + 4, by + 1, bz), b.water_src);
    assert_eq!(
        bubble_column_at(&world, &b.reg, BlockPos::new(bx + 4, by + 1, bz)),
        Some(BubbleKind::Up)
    );

    world.set(BlockPos::new(bx + 6, by, bz), b.soul_soil);
    for dy in 1..=(MAX_BUBBLE_COLUMN_HEIGHT as Coord + 2) {
        world.set(BlockPos::new(bx + 6, by + dy, bz), b.water_src);
    }
    assert_eq!(
        bubble_column_at(
            &world,
            &b.reg,
            BlockPos::new(bx + 6, by + MAX_BUBBLE_COLUMN_HEIGHT as Coord + 2, bz)
        ),
        None
    );
    assert_eq!(
        bubble_column_at(&world, &b.reg, BlockPos::new(0, Coord::MIN, 0)),
        None
    );

    let up = bubble_contact_effect(BubbleKind::Up, false);
    assert!(up.restores_oxygen && up.burn_damage == 0 && up.target_vel_y == BUBBLE_UP_SPEED);
    let down_stand = bubble_contact_effect(BubbleKind::Down, false);
    let down_sneak = bubble_contact_effect(BubbleKind::Down, true);
    assert_eq!(down_stand.burn_damage, MAGMA_BURN_DAMAGE);
    assert_eq!(down_sneak.burn_damage, 0);
    assert!(down_sneak.restores_oxygen);
    assert_eq!(down_sneak.target_vel_y, BUBBLE_DOWN_SPEED);
    assert!(bubble_step_velocity(0.0, BubbleKind::Up, 0.1) > 0.0);
    assert!(bubble_step_velocity(0.0, BubbleKind::Down, 0.1) < 0.0);
    assert_eq!(
        bubble_step_velocity(BUBBLE_UP_SPEED - 0.1, BubbleKind::Up, 1.0),
        BUBBLE_UP_SPEED
    );
}

#[test]
fn sulfur_geyser_modes_period_and_depth_mapping() {
    let b = build_registry();
    let mut world = MapWorld::new();
    let pos = BlockPos::new(10, 40, -10);
    world.set(pos, b.dense_sulfur);

    world.set(BlockPos::new(10, 41, -10), b.water_src);
    let dormant = geyser_state_at(&world, &b.reg, pos, 0).expect("geyser");
    assert_eq!(dormant.mode, GeyserMode::DormantToxic);
    assert!(!dormant.erupting && dormant.emits_toxic_gas && dormant.lift_height == 0);

    world.set(BlockPos::new(10, 39, -10), b.magma);
    for dy in 1..=4 {
        world.set(BlockPos::new(10, 40 + dy, -10), b.water_src);
    }
    let active = geyser_state_at(&world, &b.reg, pos, 0).expect("periodic active");
    assert_eq!(active.mode, GeyserMode::Periodic);
    assert!(active.erupting && !active.emits_toxic_gas);
    assert_eq!(active.water_depth, 4);
    assert_eq!(active.lift_height, GEYSER_MAX_LIFT_HEIGHT);
    let pause = geyser_state_at(&world, &b.reg, pos, GEYSER_ERUPT_DURATION_MS).expect("pause");
    assert!(!pause.erupting && pause.lift_height == 0);
    assert!(geyser_erupting(GeyserMode::Periodic, GEYSER_PERIOD_MS));

    world.set(BlockPos::new(10, 39, -10), b.lava_src);
    let cont =
        geyser_state_at(&world, &b.reg, pos, GEYSER_ERUPT_DURATION_MS + 500).expect("continuous");
    assert_eq!(cont.mode, GeyserMode::Continuous);
    assert!(cont.erupting);
    assert_eq!(geyser_lift_height(0), 0);
    assert_eq!(geyser_lift_height(1), 5);
    assert_eq!(geyser_lift_height(2), 10);
    assert_eq!(geyser_lift_height(4), 20);
    assert_eq!(geyser_lift_height(9), 20);
}
