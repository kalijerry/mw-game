//! Pure-CPU wiring tests for `mw-space-mesh`: translucent output, hull floor
//! cutoff, `light` queries, `slot` remapping, `level` clamping, empty-edit
//! no-op, `gone` cleanup, resend-during-switch, and determinism.
use mw_ring::{RingShape, SKIN_LAYERS};
use mw_scene::voxel::ChunkMesh;
use mw_space_mesh::{RingMesher, Update, STEPS};
use mw_space_store::{Space, Spaces, Wrap};
use mw_world::{coord, BlockDef, BlockId, BlockPos, Coord, Registry, AIR};
use std::collections::BTreeMap;

const SKIN: BlockId = BlockId(1);
const HULL: BlockId = BlockId(2);
const LAMP: BlockId = BlockId(3);
const GLASS: BlockId = BlockId(4);

const ALONG: Coord = 480;
const AROUND: Coord = 80;

type Shown = BTreeMap<[Coord; 3], ChunkMesh>;

fn registry() -> Registry {
    let mut r = Registry::new();
    let lamp = BlockDef {
        emission: 14,
        ..BlockDef::solid("test:lamp", 3)
    };
    let glass = BlockDef {
        opaque: false,
        translucent: true,
        ..BlockDef::solid("test:glass", 4)
    };
    for (def, id) in [
        (BlockDef::solid("test:skin", 1), SKIN),
        (BlockDef::solid("test:hull", 2), HULL),
        (lamp, LAMP),
        (glass, GLASS),
    ] {
        assert_eq!(r.register(def).unwrap(), id);
    }
    r
}

fn base_space(extra: &[(BlockPos, BlockId)]) -> (Spaces, mw_space_store::SpaceKey) {
    let mut spaces = Spaces::default();
    let key = spaces.create(Wrap::new(
        u32::try_from(ALONG).unwrap(),
        u32::try_from(AROUND).unwrap(),
    ));
    let space = spaces.get_mut(key).unwrap();
    for u in 0..ALONG {
        for s in 0..AROUND {
            for h in -coord(SKIN_LAYERS)..0 {
                space.set(BlockPos::new(u, h, s), SKIN);
            }
        }
    }
    for &(pos, id) in extra {
        space.set(pos, id);
    }
    space.take_changes();
    (spaces, key)
}

fn apply(shown: &mut Shown, update: Update) {
    for key in update.gone {
        shown.remove(&key.map(Coord::from));
    }
    for mesh in update.meshes {
        assert!(mesh.lamps.is_empty(), "ring meshes carry no world lamps");
        shown.insert(mesh.key, mesh);
    }
}

fn drain(mesher: &mut RingMesher, level: usize, r: &Registry, slot: &dyn Fn(u32) -> u16) -> Shown {
    let mut shown = Shown::new();
    while mesher.waiting() > 0 {
        apply(&mut shown, mesher.step(level, 16, r, slot));
    }
    shown
}

fn build_all(space: &Space, r: &Registry, level: usize) -> (RingMesher, Shown) {
    let mut mesher = RingMesher::new(RingShape::legacy(), &space.cells(), HULL, r);
    let mut shown = Shown::new();
    loop {
        let update = mesher.step(level, 16, r, &|t| t as u16);
        apply(&mut shown, update);
        if mesher.waiting() == 0 {
            break;
        }
    }
    (mesher, shown)
}

#[test]
fn translucent_block_emits_and_removes_separately() {
    let r = registry();
    let glass_pos = BlockPos::new(100, 20, 40);
    let (mut spaces, key) = base_space(&[(glass_pos, GLASS)]);
    let space = spaces.get_mut(key).unwrap();
    let (mut mesher, mut shown) = build_all(space, &r, 0);

    let trans_quads: usize = shown
        .values()
        .map(|m| m.translucent.indices.len() / 6)
        .sum();
    assert_eq!(trans_quads, 6, "isolated glass cube should have 6 faces");

    space.set(glass_pos, AIR);
    mesher.follow(&space.take_changes(), &r);
    let mut gone = Vec::new();
    while mesher.waiting() > 0 {
        let update = mesher.step(0, 16, &r, &|t| t as u16);
        gone.extend(update.gone.iter().copied());
        apply(&mut shown, update);
    }
    assert!(!gone.is_empty(), "empty high chunk should be reported gone");
    let remaining: usize = shown
        .values()
        .map(|m| m.translucent.indices.len() / 6)
        .sum();
    assert_eq!(remaining, 0);
}

#[test]
fn edits_below_skin_are_ignored() {
    let r = registry();
    let deep = BlockPos::new(120, -coord(SKIN_LAYERS) - 1, 20);
    let (mut spaces, key) = base_space(&[]);
    let space = spaces.get_mut(key).unwrap();
    let (_, baseline) = build_all(space, &r, 0);

    let (mut spaces_deep, deep_key) = base_space(&[(deep, LAMP)]);
    let deep_space = spaces_deep.get_mut(deep_key).unwrap();
    let (mesher_deep, with_deep) = build_all(deep_space, &r, 0);

    assert_eq!(mesher_deep.light(BlockPos::new(120, 0, 20)).block, 0);
    assert_eq!(baseline.len(), with_deep.len());
    for (k, mesh) in &baseline {
        assert_eq!(mesh.opaque, with_deep[k].opaque, "chunk {k:?} differed");
    }
}

#[test]
fn light_query_reflects_lamp_emission_and_wraps() {
    let r = registry();
    let lamp_pos = BlockPos::new(0, 0, 0);
    let (mut spaces, key) = base_space(&[(lamp_pos, LAMP)]);
    let space = spaces.get_mut(key).unwrap();
    let (mesher, _) = build_all(space, &r, 0);

    let here = mesher.light(lamp_pos);
    assert_eq!(here.block, 14);
    let across_u = mesher.light(BlockPos::new(ALONG - 1, 0, 0));
    let across_s = mesher.light(BlockPos::new(0, 0, AROUND - 1));
    assert_eq!(across_u.block, 13);
    assert_eq!(across_s.block, 13);
    assert_eq!(mesher.light(BlockPos::new(200, 0, 40)).block, 0);
}

#[test]
fn slot_callback_remaps_emitted_vertex_tiles() {
    let r = registry();
    let (mut spaces, key) = base_space(&[(BlockPos::new(10, 0, 10), LAMP)]);
    let space = spaces.get_mut(key).unwrap();
    let mut mesher = RingMesher::new(RingShape::legacy(), &space.cells(), HULL, &r);
    let shown = drain(&mut mesher, 0, &r, &|tile| (tile as u16) + 100);

    let mut saw_skin = false;
    let mut saw_lamp = false;
    for v in shown.values().flat_map(|m| &m.opaque.vertices) {
        assert!(v.tile == 101 || v.tile == 103, "unexpected tile {}", v.tile);
        saw_skin |= v.tile == 101;
        saw_lamp |= v.tile == 103;
    }
    assert!(saw_skin && saw_lamp);
}

#[test]
fn out_of_range_level_clamps_to_coarsest_step() {
    let r = registry();
    let (mut spaces, key) = base_space(&[]);
    let space = spaces.get_mut(key).unwrap();
    let (_, coarsest) = build_all(space, &r, STEPS.len() - 1);
    let (_, clamped) = build_all(space, &r, STEPS.len() + 10);

    assert_eq!(
        coarsest.keys().collect::<Vec<_>>(),
        clamped.keys().collect::<Vec<_>>()
    );
    for (k, mesh) in &coarsest {
        assert_eq!(mesh.opaque, clamped[k].opaque, "chunk {k:?} differed");
    }
}

#[test]
fn empty_follow_is_a_noop_and_resend_keeps_shown_level() {
    let r = registry();
    let (mut spaces, key) = base_space(&[]);
    let space = spaces.get_mut(key).unwrap();
    let (mut mesher, shown) = build_all(space, &r, 0);

    mesher.follow(&[], &r);
    assert_eq!(mesher.waiting(), 0);

    // Start building level 2 without finishing it, then request resend.
    mesher.resend();
    let update = mesher.step(2, 1, &r, &|t| t as u16);
    assert_eq!(update.meshes.len(), shown.len());
    assert!(update.gone.is_empty());
    let returned: BTreeMap<[Coord; 3], &ChunkMesh> =
        update.meshes.iter().map(|m| (m.key, m)).collect();
    for (k, mesh) in &shown {
        assert_eq!(returned[k].opaque, mesh.opaque, "chunk {k:?} differed");
    }
}

#[test]
fn mesh_output_is_deterministic_across_rebuilds() {
    let r = registry();
    let extras = [
        (BlockPos::new(5, 0, 5), LAMP),
        (BlockPos::new(6, 0, 5), GLASS),
        (BlockPos::new(ALONG - 1, 1, AROUND - 1), SKIN),
    ];
    let (mut spaces, key) = base_space(&extras);
    let space = spaces.get_mut(key).unwrap();

    let (_, first) = build_all(space, &r, 0);
    let (_, second) = build_all(space, &r, 0);

    assert_eq!(
        first.keys().collect::<Vec<_>>(),
        second.keys().collect::<Vec<_>>()
    );
    for (k, m1) in &first {
        let m2 = &second[k];
        assert_eq!(m1.revision, m2.revision, "revision mismatch on {k:?}");
        assert_eq!(m1.opaque, m2.opaque, "opaque mismatch on {k:?}");
        assert_eq!(
            m1.translucent, m2.translucent,
            "translucent mismatch on {k:?}"
        );
    }
}
