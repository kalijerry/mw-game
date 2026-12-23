//! S05 洞穴-矿脉耦合验收测试：断层连贯脉密度与连通率、A1/A2/A7/A8/A9 耦合与保护标记安全。

use mw_world::{ChunkPos, Coord, Registry};
use mw_worldgen::access::{digest, ChunkAccess, Slab};
use mw_worldgen::cave_graph::region_nodes;
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::fault_ore_hook::{fault_for_node, FaultOreBoostStage, A4_ORE_WALL_DEPTH};
use mw_worldgen::generator::{GenCtx, WorldGen};
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::ores::ScatteredDeposits;
use mw_worldgen::palette::{BlockId, Palette};
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::v2_dispatch::CaveBlocksV2;
use mw_worldgen::vein_chimney::{apply_chimney_coupling_with, chimney_for_node};
use mw_worldgen::vein_fault::{apply_fault_veins_with, is_coherent_fault_ore};
use mw_worldgen::vein_pocket::{apply_pocket_coupling_with, pocket_for_node};
use mw_worldgen::vein_types::VEIN_VERSION;
use std::collections::BTreeSet;

fn palette() -> Palette {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap()
}

fn find_node(seed: i64, kind: CaveKind) -> mw_worldgen::cave_graph::CaveNode {
    for rz in -6..=6 {
        for rx in -6..=6 {
            for n in region_nodes(seed, rx, rz) {
                if n.kind == kind {
                    return n;
                }
            }
        }
    }
    panic!("no node of kind {kind:?}");
}

#[test]
fn fault_veins_clear_density_floor_and_beat_random_connectivity() {
    let seed = 42_i64;
    let mut fp = None;
    for rz in -6..=6 {
        for rx in -6..=6 {
            for n in region_nodes(seed, rx, rz) {
                if let Some(f) = fault_for_node(seed, &n) {
                    fp = Some(f);
                    break;
                }
            }
            if fp.is_some() {
                break;
            }
        }
        if fp.is_some() {
            break;
        }
    }
    let fp = fp.expect("must find active A4 fault plane");
    let (mut wall, mut coh_set, mut rnd_set) = (0usize, BTreeSet::new(), BTreeSet::new());
    for y in (fp.py - 16).max(12)..=(fp.py + 16).min(56) {
        for z in fp.pz - 24..=fp.pz + 24 {
            for x in fp.px - 24..=fp.px + 24 {
                if fp.strike_t(x, z).abs() > fp.half_len {
                    continue;
                }
                let d = fp.signed_distance(seed, x, y, z).abs();
                if !(fp.half_w..=fp.half_w + A4_ORE_WALL_DEPTH).contains(&d) {
                    continue;
                }
                wall += 1;
                if is_coherent_fault_ore(seed, &fp, x, y, z) {
                    coh_set.insert((x, y, z));
                }
                if below(hash3_versioned(VEIN_VERSION, seed, 0xE5C, x, y, z), 100) < 12 {
                    rnd_set.insert((x, y, z));
                }
            }
        }
    }
    assert!(wall > 100, "wall={wall}");
    let density = coh_set.len() * 100 / wall;
    assert!(density >= 8, "density={density}% < 8%");
    let conn = |set: &BTreeSet<(i64, i64, i64)>| {
        if set.is_empty() {
            return 0.0;
        }
        let linked = set
            .iter()
            .filter(|&&(x, y, z)| {
                [
                    (1, 0, 0),
                    (-1, 0, 0),
                    (0, 1, 0),
                    (0, -1, 0),
                    (0, 0, 1),
                    (0, 0, -1),
                ]
                .iter()
                .any(|&(dx, dy, dz)| set.contains(&(x + dx, y + dy, z + dz)))
            })
            .count();
        linked as f64 / set.len() as f64
    };
    let (c_coh, c_rnd) = (conn(&coh_set), conn(&rnd_set));
    assert!(
        c_coh >= 0.70 && c_coh > c_rnd + 0.15,
        "coherent={c_coh:.2}, random={c_rnd:.2}, density={density}%"
    );
}

#[test]
fn karst_geode_aquifer_and_thermal_chimney_couplings_are_reproducible() {
    let p = palette();
    let seed = 42;
    for kind in [
        CaveKind::A1Sinkhole,
        CaveKind::A2Travertine,
        CaveKind::A7Aquifer,
        CaveKind::A8Geode,
        CaveKind::A8Halite,
    ] {
        let n = find_node(seed, kind);
        let a = pocket_for_node(seed, &n, &p).unwrap();
        let b = pocket_for_node(seed, &n, &p).unwrap();
        assert_eq!(a, b);
    }
    let a9 = find_node(seed, CaveKind::A9Geothermal);
    let ch = chimney_for_node(seed, &a9, &p).unwrap();
    assert_eq!(ch, chimney_for_node(seed, &a9, &p).unwrap());
    assert!(ch.root.is_some());
    assert!(ch.capsules.len() >= 3); // 底部母脉 + >=2 条烟囱柱
    let dx = ch.aabb.max.x - ch.aabb.min.x + 1;
    let dy = ch.aabb.max.y - ch.aabb.min.y + 1;
    let dz = ch.aabb.max.z - ch.aabb.min.z + 1;
    let vol = (dx * dy * dz) as u64;
    assert!(vol >= 3_000, "chimney bbox vol={vol}");
}

#[test]
fn protection_flags_and_special_blocks_are_never_overwritten() {
    let p = palette();
    let rind = BlockId(950);
    let sinter = BlockId(951);
    let opt = CaveBlocksV2 {
        geode_rind: Some(rind),
        vent_sinter: Some(sinter),
        ..CaveBlocksV2::default()
    };
    let deps = ScatteredDeposits::native_default(&p);
    let (h, c) = (LayeredTerrain::default(), LatticeClimate::default());
    let ctx = GenCtx {
        seed: 42,
        palette: &p,
        height: &h,
        climate: &c,
        deposits: &deps,
    };
    let n = find_node(42, CaveKind::A9Geothermal);
    let pos = ChunkPos::new(
        n.x.div_euclid(16) as Coord,
        n.y.div_euclid(16) as Coord,
        n.z.div_euclid(16) as Coord,
    );
    let mut slab = Slab::new(pos, p.decor.limestone);
    let (ox, oy, oz) = slab.origin();
    let mut mask = CaveMask::empty();
    for lz in 0..16 {
        for ly in 0..16 {
            for lx in 0..16 {
                if (lx + ly + lz) % 3 == 0 {
                    mask.add_flags(lx, ly, lz, CaveMask::FLAG_PROTECT | CaveMask::FLAG_LINED);
                } else if (lx + lz) % 5 == 0 {
                    slab.set(ox + lx as i64, oy + ly as i64, oz + lz as i64, rind);
                } else if (ly + lz) % 7 == 0 {
                    slab.set(ox + lx as i64, oy + ly as i64, oz + lz as i64, sinter);
                }
            }
        }
    }
    let before = slab.chunk.clone();
    apply_fault_veins_with(&ctx, Some(&mask), Some(&opt), &mut slab);
    apply_pocket_coupling_with(&ctx, Some(&mask), Some(&opt), &mut slab);
    apply_chimney_coupling_with(&ctx, Some(&mask), Some(&opt), &mut slab);
    FaultOreBoostStage::new().apply_coupled_with_mask(&ctx, Some(&mask), &mut slab);
    for lz in 0..16 {
        for ly in 0..16 {
            for lx in 0..16 {
                let (wx, wy, wz) = (ox + lx as i64, oy + ly as i64, oz + lz as i64);
                let orig = before.get(mw_world::LocalPos::new(lx as u8, ly as u8, lz as u8));
                if mask.is_protected(lx, ly, lz) || orig == rind || orig == sinter {
                    assert_eq!(slab.get(wx, wy, wz), Some(orig));
                }
            }
        }
    }
}

#[test]
fn v1_standard_remains_untouched_by_coupling_modules() {
    let p = palette();
    let v1 = WorldGen::standard(42, p.clone());
    let v2_skel = WorldGen::standard_v2(42, p);
    let pos = ChunkPos::new(0, 2, 0);
    assert_eq!(digest(&v1.chunk(pos)), digest(&v2_skel.chunk(pos)));
}
