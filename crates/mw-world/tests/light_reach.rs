//! 从采样位置独立推导被标记的网格，包含棱、角与跨区彩色灯。
use mw_world::{light::apply_region_with_mesh, *};
use std::collections::{BTreeSet, HashMap};

const C: ChunkPos = ChunkPos::new(-3_000_000_000, 0, -6);

fn chunks() -> impl Iterator<Item = ChunkPos> {
    C.neighbors26().into_iter().chain([C])
}

fn lit(reg: &Registry) -> World {
    let mut w = World::new();
    for p in chunks() {
        w.insert_chunk(p, Chunk::default());
    }
    FloodLight.update(&mut w, reg);
    w.take_dirty();
    w
}

#[test]
fn surface_marks_exactly_the_meshes_whose_halo_contains_a_change() {
    let reg = Registry::new();
    let mut w = lit(&reg);
    let mut cells = [0xf0; CHUNK_VOLUME];
    for x in [0, 8, 15] {
        for y in [0, 8, 15] {
            for z in [0, 8, 15] {
                let local = LocalPos::new(x, y, z);
                let at = C.origin().offset([x.into(), y.into(), z.into()]);
                let want: BTreeSet<_> = chunks()
                    .filter(|p| {
                        let low = p.origin();
                        [at.x - low.x, at.y - low.y, at.z - low.z]
                            .into_iter()
                            .all(|v| (-1..=16).contains(&v))
                    })
                    .collect();
                cells[local.index()] ^= 1;
                let mut region = compute_region(&w, &reg, C);
                region.levels[13] = Some(LightRows::new(&cells));
                let changed = apply_region_with_mesh(&mut w, &reg, C, region, |_| false);
                assert_eq!(changed, [C]);
                assert_eq!(
                    w.take_dirty().into_iter().collect::<BTreeSet<_>>(),
                    want,
                    "{local:?}"
                );
            }
        }
    }
}

#[test]
fn wide_sampling_and_unsettled_inputs_are_conservative_but_stale_jobs_do_nothing() {
    let reg = Registry::new();
    let mut w = lit(&reg);
    let inner = C.origin().offset([7, 7, 7]);
    let far = C.offset([-1, 1, 1]);
    let mut region = compute_region(&w, &reg, C);
    let mut cells = [0xf0; CHUNK_VOLUME];
    cells[inner.local().index()] ^= 1;
    region.levels[13] = Some(LightRows::new(&cells));
    apply_region_with_mesh(&mut w, &reg, C, region, |p| p == far);
    assert_eq!(w.take_dirty(), [far, C]);
    let stale = compute_region(&w, &reg, C);
    w.set_light_chunk(far, Box::new([0; CHUNK_VOLUME]));
    assert!(apply_region_with_mesh(&mut w, &reg, C, stale, |_| true).is_empty());
    assert!(w.take_dirty().is_empty());
    assert!(w.light_dirty(C));
    w.mark_light_dirty(C);
    let region = compute_region(&w, &reg, C);
    apply_region_with_mesh(&mut w, &reg, C, region, |_| false);
    assert_eq!(w.take_dirty().len(), 27);
}

#[test]
fn coloured_sources_behind_a_wall_rebuild_tint_even_for_equal_strength() {
    let mut reg = Registry::new();
    let wall = reg.register(BlockDef::solid("base:wall", 1)).unwrap();
    let mut lamp = BlockDef::solid("base:red", 2);
    lamp.emission = 14;
    lamp.emission_color = [255, 0, 0];
    let red = reg.register(lamp.clone()).unwrap();
    lamp.name = "base:blue".into();
    lamp.emission_color = [0, 0, 255];
    let blue = reg.register(lamp).unwrap();
    let mut w = lit(&reg);
    let at = C.origin().offset([13, 8, 8]);
    let side = C.offset([1, 0, 0]);
    for y in 0..16 {
        for z in 0..16 {
            w.set_block(C.origin().offset([15, y, z]), wall);
        }
    }
    w.set_block(side.origin().offset([3, 8, 8]), red);
    w.set_block(side.origin().offset([1, 7, 8]), wall);
    FloodLight.update(&mut w, &reg);
    w.take_dirty();
    let mut meshes: HashMap<_, _> = chunks()
        .map(|p| (p, FaceCullMesher.mesh(&w, &reg, p)))
        .collect();
    // 右侧始终有一盏红灯，先换成蓝光再拆，避免把红光叠红光误判成变色。
    for (i, id) in [blue, red, blue, red, blue, AIR].into_iter().enumerate() {
        let old = meshes[&side].clone();
        if i == 3 {
            w.set_block(at, id).unwrap();
        } else if id == red {
            w.edit_chunk(C, &[(at.local(), id)], &reg);
        } else {
            w.set_block_with(at, id, &reg).unwrap();
        }
        FloodLight.update(&mut w, &reg);
        let dirty = w.take_dirty();
        assert!(dirty.contains(&side));
        for p in dirty {
            meshes.insert(p, FaceCullMesher.mesh(&w, &reg, p));
        }
        for p in chunks() {
            assert_eq!(meshes[&p], FaceCullMesher.mesh(&w, &reg, p));
        }
        assert!(old != meshes[&side], "第 {i} 次编辑应改变薄墙另一侧的色调");
    }
}
