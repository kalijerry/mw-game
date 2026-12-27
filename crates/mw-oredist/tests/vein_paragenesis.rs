//! S04 验收测试：斑岩同心壳层体积比、矿根 WRR 步长无关性、6 域可达性与旧 JSON 兼容。

use mw_oredist::world_ore::Drill;
use mw_oredist::{builtin_tables, parse_table, validate_tables, vein_deposits_in_rect};
use mw_worldgen::palette::BlockId;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::vein_grade::{
    grade_at, GradeTier, BASE_EQUIVALENT_MICRO, BLAST_EQUIVALENT_CAP_MICRO,
};
use mw_worldgen::vein_shapes::{build_vein, eval_vein};
use mw_worldgen::vein_types::{Vec3i, VeinArchetype};

#[test]
fn porphyry_dome_has_at_least_three_shells_and_outer_halo_is_triple_core() {
    let v = build_vein(
        42,
        101,
        VeinArchetype::PorphyryDome,
        Vec3i::new(0, 52, 0),
        BlockId(1),
        BlockId(2),
    );
    let mut counts = [0u64; 4];
    for z in v.aabb.min.z..=v.aabb.max.z {
        for y in v.aabb.min.y..=v.aabb.max.y {
            for x in v.aabb.min.x..=v.aabb.max.x {
                let pt = Vec3i::new(x, y, z);
                if let Some(hit) = eval_vein(42, &v, pt) {
                    if !hit.is_root {
                        let tier = grade_at(42, pt, hit.ratio_q10, hit.is_stringer);
                        counts[tier as usize] += 1;
                    }
                }
            }
        }
    }
    let present = counts.iter().filter(|&&c| c > 0).count();
    let rich = counts[GradeTier::Rich as usize];
    let outer = counts[GradeTier::Standard as usize]
        + counts[GradeTier::LowGrade as usize]
        + counts[GradeTier::Alteration as usize];
    assert!(present >= 3, "expected >=3 shells, got {counts:?}");
    assert!(rich > 0 && outer >= rich * 3, "outer={outer}, rich={rich}");
}

#[test]
fn root_wrr_matches_across_1s_10s_and_100s_granularity() {
    let weights = [7u32, 2, 1];
    let mut d1 = Drill::new(1, &weights).unwrap();
    let mut d10 = Drill::new(1, &weights).unwrap();
    let mut d100 = Drill::new(1, &weights).unwrap();
    let mut s1 = Vec::new();
    let mut s10 = Vec::new();
    for _ in 0..100 {
        s1.extend(d1.advance(1_000));
    }
    for _ in 0..10 {
        s10.extend(d10.advance(10_000));
    }
    let s100 = d100.advance(100_000);
    assert_eq!(s1, s10);
    assert_eq!(s1, s100);
    assert_eq!(d1.produced(), 10);
    assert_eq!(d10.produced(), 10);
    assert_eq!(d100.produced(), 10);
    assert_eq!(s1, vec![0, 0, 1, 0, 0, 2, 0, 0, 1, 0]);
}

#[test]
fn all_six_builtin_regions_pass_reachability_and_have_vein_tables() {
    let tables = builtin_tables().unwrap();
    assert_eq!(tables.len(), 6);
    assert!(validate_tables(&tables).is_empty());
    for t in &tables {
        assert!(t.vein_table.is_some(), "{} 缺少 vein_table", t.region);
    }
    let home = tables.iter().find(|t| t.region == "home").unwrap();
    let list =
        vein_deposits_in_rect(home, 7, &LayeredTerrain::default(), [-256, -256, 256, 256]).unwrap();
    assert!(!list.is_empty());
    for d in &list {
        let sum: u16 = d.grade_pct.iter().map(|&v| u16::from(v)).sum();
        assert_eq!(sum, 100);
    }
}

#[test]
fn legacy_json_without_vein_table_still_parses() {
    let legacy = r#"{
        "region": "home",
        "pass_level": 0,
        "bands": { "shallow": [48, 80], "mid": [24, 47], "deep": [5, 23] },
        "kinds": [{
            "id": "home_iron", "weight": 10, "y": [40, 80], "radius": 6,
            "main": ["ore_iron", 7], "companions": [["ore_copper", 2]],
            "trace": ["ore_zinc", 1], "root": 0
        }],
        "specialty": [],
        "scatter": null,
        "fluids": { "weights": [["water", 1]], "empty": 1 }
    }"#;
    let parsed = parse_table(legacy).unwrap();
    assert!(parsed.vein_table.is_none());
}

#[test]
fn no_poor_or_rich_ore_block_variants_and_blast_cap_holds() {
    let blocks = mw_pack_index::blocks_json(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    )))
    .unwrap();
    for line in blocks.lines() {
        let t = line.trim();
        if t.starts_with("\"base:ore_") {
            assert!(!t.contains("_poor\"") && !t.contains("_rich\""), "{t}");
        }
    }
    for tier in GradeTier::ALL {
        assert!(tier.blast_equivalent_micro() <= BLAST_EQUIVALENT_CAP_MICRO);
    }
    assert_eq!(BLAST_EQUIVALENT_CAP_MICRO, BASE_EQUIVALENT_MICRO / 4);
}
