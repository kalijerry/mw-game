//! S06 验收测试：100 组种子起步区保底、零假铁帽、≥ 70% 可读性覆盖率与 v1 零回归。

use mw_world::{ChunkPos, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::guarantee::{find_spawn_guaranteed, GuaranteePreset};
use mw_worldgen::palette::Palette;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::vein_clues::{
    clue_matches_vein, clue_spec, is_shallow_or_mid, talus_density_permille, MAX_TALUS_RADIUS,
    VEIN_CLUE_STAGE_NAME,
};
use mw_worldgen::vein_flora_clues::VEIN_FLORA_CLUE_STAGE_NAME;
use mw_worldgen::vein_layout::veins_intersecting;
use mw_worldgen::vein_types::{Vec3i, VeinAabb};
use mw_worldgen::{check_starter_v2, starter_ores_v2, SpawnPreset, WorldGen};

fn make_palette() -> Palette {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap()
}

#[test]
fn talus_density_strictly_decreases_away_from_outcrop() {
    let mut prev = talus_density_permille(0);
    assert!(prev > 0);
    for d in 1..=MAX_TALUS_RADIUS {
        let cur = talus_density_permille(d);
        assert!(cur > 0 && cur < prev, "d={d} prev={prev} cur={cur}");
        prev = cur;
    }
    assert_eq!(talus_density_permille(MAX_TALUS_RADIUS + 1), 0);
    assert_eq!(talus_density_permille(-1), 0);
}

#[test]
fn hundred_seeds_have_zero_false_gossans_and_at_least_70_percent_readability() {
    let palette = make_palette();
    let prov = LayeredProvinces::default();
    let mut shallow_total = 0u64;
    let mut shallow_visible = 0u64;
    let mut clues_checked = 0u64;
    let mut false_gossans = 0u64;

    for seed in 1..=100_i64 {
        let wg = WorldGen::standard_v2_veins(seed * 97 + 13, palette.clone());
        let bounds = VeinAabb::new(Vec3i::new(-384, 0, -384), Vec3i::new(384, 160, 384));
        let veins = veins_intersecting(
            wg.seed,
            bounds,
            &*wg.height,
            &*wg.climate,
            &prov,
            &wg.palette,
        );
        for v in &veins {
            let spec = clue_spec(wg.seed, v, &*wg.height);
            if is_shallow_or_mid(v, &*wg.height, wg.seed) {
                shallow_total += 1;
                if spec.visible {
                    shallow_visible += 1;
                }
            }
            if spec.visible {
                clues_checked += 1;
                if !clue_matches_vein(v, spec.gossan_xz.0, spec.gossan_xz.1) {
                    false_gossans += 1;
                }
            }
        }
    }

    assert!(clues_checked > 100, "clues_checked={clues_checked}");
    assert_eq!(false_gossans, 0, "假铁帽必须严格为 0%");
    assert!(
        shallow_visible * 100 >= shallow_total * 70,
        "浅/中层可读性须 >= 70%: {shallow_visible}/{shallow_total}"
    );
}

#[test]
fn hundred_seeds_starter_v2_guarantee_passes_at_least_98_percent() {
    let palette = make_palette();
    let spawn_preset = SpawnPreset::default();
    let g_preset = GuaranteePreset {
        required: Vec::new(),
        starter_ores: starter_ores_v2(),
        starter_flora: false,
        ..GuaranteePreset::default()
    };
    let mut passed = 0u32;
    let total = 100u32;

    for i in 1..=total as i64 {
        let mut wg = WorldGen::standard_v2_veins(i * 131 + 7, palette.clone());
        let Ok((spawn, overrides)) = find_spawn_guaranteed(&wg, &spawn_preset, &g_preset) else {
            continue;
        };
        wg.apply_guarantee(overrides);
        let report = check_starter_v2(&wg, (spawn.x, spawn.z));
        if report.passed() {
            passed += 1;
        }
    }

    assert!(
        passed >= 98,
        "100 组种子起步区保底通过率须 >= 98%: {passed}/{total}"
    );
}

#[test]
fn v2_clue_stages_are_deterministic_and_keep_v1_untouched() {
    let palette = make_palette();
    let v1 = WorldGen::standard(42, palette.clone());
    assert!(!v1.stage_names().contains(&VEIN_CLUE_STAGE_NAME));
    assert!(!v1.stage_names().contains(&VEIN_FLORA_CLUE_STAGE_NAME));

    let v2a = WorldGen::standard_v2_veins(42, palette.clone());
    let v2b = WorldGen::standard_v2_veins(42, palette);
    assert!(v2a.stage_names().contains(&VEIN_CLUE_STAGE_NAME));
    assert!(v2a.stage_names().contains(&VEIN_FLORA_CLUE_STAGE_NAME));
    for cy in 2..=6 {
        let pos = ChunkPos::new(0, cy, 0);
        assert_eq!(digest(&v2a.chunk(pos)), digest(&v2b.chunk(pos)));
    }
    let p = ChunkPos::new(1, 4, -1);
    assert_eq!(digest(&v1.chunk(p)), digest(&v1.chunk(p)));
}
