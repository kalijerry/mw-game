//! 气泡柱、间歇泉升降机、冰道滑移、水体接触状态转移与刷块接线的跨模块集成测试。

use mw_mod_voxel_sim::bubble_step::*;
use mw_mod_voxel_sim::{PhysicsRead, PhysicsState, Pos};
use mw_world::*;
use std::collections::BTreeMap;

const LAVA: &str = "base:lava";
const SOUL: &str = "base:soul_soil";
const SIGN: &str = "base:oak_sign";
const PLATE: &str = "base:stone_pressure_plate";
const GATE: &str = "base:oak_fence_gate";
const BUTTON: &str = "base:stone_button";
const POWDER: &str = "base:test_powder";

enum Source<'a> {
    Map(BTreeMap<Pos, BlockId>),
    World(&'a World),
}

struct View<'a> {
    src: Source<'a>,
    reg: &'a Registry,
    powder: BlockId,
    hardened: BlockId,
}

impl PhysicsRead for View<'_> {
    fn block(&self, p: Pos) -> Option<BlockId> {
        match &self.src {
            Source::Map(m) => m.get(&p).copied(),
            Source::World(w) => w.block(BlockPos::new(p[0], p[1], p[2])),
        }
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.reg
    }
    fn water_contact_product(&self, block: BlockId) -> Option<BlockId> {
        (block == self.powder).then_some(self.hardened)
    }
}

fn id(reg: &Registry, name: &str) -> BlockId {
    reg.lookup(name).unwrap()
}

fn test_registry() -> Registry {
    let mut reg = Registry::new();
    let solid = [STONE_BLOCK, BASALT_BLOCK, ICE_BLOCK, PACKED_ICE_BLOCK];
    let ice_ext = [BLUE_ICE_BLOCK, BRITTLE_ICE_BLOCK, MUD_BLOCK, CLAY_BLOCK];
    let heat = [DRIPSTONE_SPIKE_BLOCK, MAGMA_BLOCK, DENSE_SULFUR_BLOCK, SOUL];
    let blockers = [SIGN, PLATE, GATE, BUTTON];
    for name in solid.into_iter().chain(ice_ext).chain(heat).chain(blockers) {
        reg.register(BlockDef::solid(name, 1)).unwrap();
    }
    let mut powder = BlockDef::solid(POWDER, 1);
    powder.falling = true;
    reg.register(powder).unwrap();
    let w = (WATER_BLOCK, 2, FluidClass::Water, 7, 5);
    let l = (LAVA, 3, FluidClass::Lava, 3, 30);
    for (name, texture, class, max_flow, tick_interval) in [w, l] {
        let is_w = class == FluidClass::Water;
        let spec = FluidSpec {
            name: name.into(),
            texture,
            class,
            max_flow,
            tick_interval,
            infinite: is_w,
            translucent: is_w,
            emission: if is_w { 0 } else { 15 },
            light_filter: u8::from(is_w),
        };
        reg.register_fluid(spec).unwrap();
    }
    reg
}

fn map_view<'a>(reg: &'a Registry, cells: BTreeMap<Pos, BlockId>) -> View<'a> {
    let (powder, hardened) = (id(reg, POWDER), id(reg, STONE_BLOCK));
    View {
        src: Source::Map(cells),
        reg,
        powder,
        hardened,
    }
}

fn assert_close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-5, "{a} != {b}");
}

#[test]
fn bubble_column_up_down_and_step_subdivision_large_neg_coords() {
    let reg = test_registry();
    let water = id(&reg, WATER_BLOCK);
    let flow = reg.fluid_block(reg.fluid(water).unwrap().kind, 4).unwrap();
    let (soul, magma, stone) = (id(&reg, SOUL), id(&reg, MAGMA_BLOCK), id(&reg, STONE_BLOCK));
    let anchors: [Pos; 2] = [
        [-3_000_000_000_000, -40, -1_500_000_000_000],
        [4_000_000_000_000, 100, 5_000_000_000_000],
    ];
    let mut cells = BTreeMap::new();
    for [ax, ay, az] in anchors {
        cells.insert([ax, ay, az], soul);
        cells.insert([ax + 4, ay, az], magma);
        cells.insert([ax + 8, ay, az], stone);
        cells.insert([ax + 8, ay + 1, az], water);
        cells.insert([ax + 12, ay, az], soul);
        cells.insert([ax + 12, ay + 1, az], flow);
        for dy in 1..=3 {
            cells.insert([ax, ay + dy, az], water);
            cells.insert([ax + 4, ay + dy, az], water);
        }
    }
    let view = map_view(&reg, cells);
    let mut out = Vec::new();
    for [ax, ay, az] in anchors {
        let up = sample_bubble_column(&view, [ax, ay + 3, az], false).unwrap();
        assert_eq!(up.kind, BubbleKind::Up);
        assert_eq!((up.depth_below, up.contact.burn_damage), (2, 0));
        assert!(up.contact.restores_oxygen && up.contact.target_vel_y == BUBBLE_UP_SPEED);
        let down = sample_bubble_column(&view, [ax + 4, ay + 2, az], false).unwrap();
        assert_eq!(down.kind, BubbleKind::Down);
        assert_eq!(
            (down.depth_below, down.contact.burn_damage),
            (1, MAGMA_BURN_DAMAGE)
        );
        assert!(down.contact.restores_oxygen && down.contact.target_vel_y == BUBBLE_DOWN_SPEED);
        let sneak = sample_bubble_column(&view, [ax + 4, ay + 2, az], true).unwrap();
        assert_eq!(sneak.contact.burn_damage, 0);
        assert!(sample_bubble_column(&view, [ax + 8, ay + 1, az], false).is_none());
        assert!(sample_bubble_column(&view, [ax + 12, ay + 1, az], false).is_none());
        let (v1, _) = step_bubble_velocity(&view, [ax, ay + 3, az], 0.0, false, 0.2).unwrap();
        let (vm, _) = step_bubble_velocity(&view, [ax, ay + 3, az], 0.0, false, 0.1).unwrap();
        let (v2, _) = step_bubble_velocity(&view, [ax, ay + 3, az], vm, false, 0.1).unwrap();
        assert_close(v1, v2);
        out.push((up, down, sneak, v1));
    }
    assert_eq!(out[0], out[1]);
}

#[test]
fn geyser_erupt_pause_cycle_depth_scaling_and_step_consistency() {
    let reg = test_registry();
    let sulfur = id(&reg, DENSE_SULFUR_BLOCK);
    let (lava, magma, water) = (id(&reg, LAVA), id(&reg, MAGMA_BLOCK), id(&reg, WATER_BLOCK));
    let (bx, by, bz): (Coord, Coord, Coord) = (-2_500_000_000_000, 20, 3_500_000_000_000);
    let mut cells = BTreeMap::new();
    for depth in 1..=4 as Coord {
        let x = bx + depth * 4;
        cells.extend([([x, by - 1, bz], lava), ([x, by, bz], sulfur)]);
        for dy in 1..=depth {
            cells.insert([x, by + dy, bz], water);
        }
    }
    let (px, dx) = (bx + 32, bx + 40);
    cells.insert([px, by - 1, bz], magma);
    cells.insert([px, by, bz], sulfur);
    cells.insert([px, by + 1, bz], water);
    cells.insert([px, by + 2, bz], water);
    cells.insert([dx, by, bz], sulfur);
    cells.insert([dx, by + 1, bz], water);
    let view = map_view(&reg, cells);
    for depth in 1..=4 as Coord {
        let o = step_geyser(&view, [bx + depth * 4, by, bz], GEYSER_PERIOD_MS * 2).unwrap();
        assert_eq!(o.state.mode, GeyserMode::Continuous);
        assert!(o.state.erupting && !o.emits_toxic_gas);
        assert_eq!(o.state.lift_height, (depth as u8) * 5);
        assert_eq!(o.top_y, Some(by + depth * 5));
    }
    let max_p = [bx + 16, by, bz];
    let top = by + Coord::from(GEYSER_MAX_LIFT_HEIGHT);
    assert!(step_geyser_entity_velocity(&view, max_p, by, 0.0, 0, 0.1).is_none());
    assert!(step_geyser_entity_velocity(&view, max_p, top + 1, 0.0, 0, 0.1).is_none());
    let (v1, _) = step_geyser_entity_velocity(&view, max_p, top, 0.0, 0, 0.2).unwrap();
    let (vm, _) = step_geyser_entity_velocity(&view, max_p, top, 0.0, 0, 0.1).unwrap();
    let (v2, _) = step_geyser_entity_velocity(&view, max_p, top, vm, 0, 0.1).unwrap();
    assert_close(v1, v2);
    let p_a = [(0, true), (GEYSER_ERUPT_DURATION_MS - 1, true)];
    let p_b = [
        (GEYSER_ERUPT_DURATION_MS, false),
        (GEYSER_PERIOD_MS - 1, false),
    ];
    for (t, expect) in p_a.into_iter().chain(p_b).chain([(GEYSER_PERIOD_MS, true)]) {
        let o = step_geyser(&view, [px, by, bz], t).unwrap();
        assert_eq!(o.state.mode, GeyserMode::Periodic);
        assert_eq!(o.state.erupting, expect);
        let vel = step_geyser_entity_velocity(&view, [px, by, bz], by + 5, 0.0, t, 0.1);
        assert_eq!(vel.is_some(), expect);
    }
    let dormant = step_geyser(&view, [dx, by, bz], 0).unwrap();
    assert_eq!(dormant.state.mode, GeyserMode::DormantToxic);
    assert!(!dormant.state.erupting && dormant.emits_toxic_gas);
}

#[test]
fn ice_slide_flow_inertia_blockers_and_step_consistency() {
    let reg = test_registry();
    let ice = [STONE_BLOCK, ICE_BLOCK, PACKED_ICE_BLOCK, BLUE_ICE_BLOCK];
    let blk = [SIGN, PLATE, GATE, BUTTON];
    let cells = ice
        .into_iter()
        .chain(blk)
        .enumerate()
        .map(|(i, n)| ([i as Coord, 0, 0], id(&reg, n)))
        .collect();
    let view = map_view(&reg, cells);
    let v: Vec<f32> = (0..4 as Coord)
        .map(|x| step_ice_slide(&view, [x, 0, 0], [10.0, 0.0], [0.0, 0.0], 0.1)[0])
        .collect();
    assert!(v[3] > v[2] && v[2] > v[1] && v[1] > v[0]);
    let one = step_ice_slide(&view, [3, 0, 0], [12.0, -3.0], [0.0, 0.0], 0.2);
    let mid = step_ice_slide(&view, [3, 0, 0], [12.0, -3.0], [0.0, 0.0], 0.1);
    let two = step_ice_slide(&view, [3, 0, 0], mid, [0.0, 0.0], 0.1);
    assert_close(one[0], two[0]);
    assert_close(one[1], two[1]);
    let accel = step_ice_slide(&view, [3, 0, 0], [0.0, 0.0], [8.0, 0.0], 0.1)[0];
    let over = step_ice_slide(&view, [3, 0, 0], [14.0, 0.0], [8.0, 0.0], 0.1)[0];
    assert!(accel > 0.0 && accel <= 8.0 && over > 8.0 && over < 14.0);
    for x in 4..=7 as Coord {
        assert!(is_fluid_blocker_only(&view, [x, 0, 0]));
    }
    assert!(!is_fluid_blocker_only(&view, [0, 0, 0]) && !is_fluid_blocker_only(&view, [3, 0, 0]));
}

#[test]
fn water_contact_transitions_seam_and_regen_determinism() {
    let reg = test_registry();
    let (stone, powder, water) = (
        id(&reg, STONE_BLOCK),
        id(&reg, POWDER),
        id(&reg, WATER_BLOCK),
    );
    let lava_flow = reg
        .fluid_block(reg.fluid(id(&reg, LAVA)).unwrap().kind, 5)
        .unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    world.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::default());
    let mut set = |x, y, z, b| world.set_block(BlockPos::new(x, y, z), b);
    set(2, 1, 2, stone);
    set(2, 2, 2, powder);
    set(3, 2, 2, water);
    set(8, 1, 2, stone);
    set(8, 2, 2, powder);
    set(15, 1, 4, stone);
    set(15, 2, 4, powder);
    set(16, 2, 4, water);
    let view = View {
        src: Source::World(&world),
        reg: &reg,
        powder,
        hardened: stone,
    };
    let (mut single, mut fine) = (PhysicsState::new(), PhysicsState::new());
    for s in [&mut single, &mut fine] {
        s.notify_changed_many(&view, &[[2, 2, 2], [8, 2, 2]]);
        s.notify_chunk(&view, [1, 0, 0]);
    }
    let single_sets: BTreeMap<Pos, BlockId> = single.advance(&view, 180).sets.into_iter().collect();
    let mut fine_sets = BTreeMap::new();
    for t in [60, 120, 180] {
        fine_sets.extend(fine.advance(&view, t).sets);
    }
    assert_eq!(single_sets.get(&[2, 2, 2]), Some(&stone));
    assert_eq!(single_sets.get(&[15, 2, 4]), Some(&stone));
    assert!(!single_sets.contains_key(&[8, 2, 2]) && single_sets == fine_sets);

    let (bx, bz): (Coord, Coord) = (-1_000_000_000_000, 2_000_000_000_000);
    let mut rc = BTreeMap::new();
    rc.insert([bx, 10, bz], lava_flow);
    rc.insert([bx, 9, bz], id(&reg, SOUL));
    rc.insert([bx + 1, 10, bz], id(&reg, BLUE_ICE_BLOCK));
    rc.insert([bx + 10, 10, bz], water);
    rc.insert([bx + 11, 10, bz], id(&reg, BLUE_ICE_BLOCK));
    rc.insert([bx + 20, 10, bz], id(&reg, MUD_BLOCK));
    rc.insert([bx + 20, 8, bz], id(&reg, DRIPSTONE_SPIKE_BLOCK));
    let rv = map_view(&reg, rc);
    let (p1, p2, p3) = ([bx, 10, bz], [bx + 10, 10, bz], [bx + 20, 10, bz]);
    assert_eq!(check_fluid_regen(&rv, p1), Some(RegenProduct::Basalt));
    assert_eq!(check_fluid_regen(&rv, p2), Some(RegenProduct::BrittleIce));
    let clay_out = step_mud_dehydration(&rv, p3);
    assert_eq!(clay_out, Some((p3, id(&reg, CLAY_BLOCK))));
    let (a, b) = ([p1, p2, p3, p1], [p3, p2, p1]);
    assert_eq!(
        step_regen_candidates(&rv, &a),
        step_regen_candidates(&rv, &b)
    );
}
