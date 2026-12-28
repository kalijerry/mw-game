//! 培养罐规则、基因库概率预览与实际孵化分布一致性、以及全链路里程碑存档验收测试。

use mw_genome::{offspring_dist, Gene, Genome, KeyedRoller};
use mw_husbandry::{bee_genome_bytes, bee_schema};
use mw_mod_culture::{
    incubation_cost, is_core_strain, preview_cross, preview_cross_from_hex, residue_micro,
    summarize_preview, tubes_done, vat_constants, CultureModule, CultureSnapshot, CultureView,
    Preview, Target, Want, CULTURE_ID, INCUBATE_MS,
};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world() -> World {
    ModuleSet::new()
        .add(CultureModule)
        .build(WorldConfig {
            seed: 19,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap()
}

fn run(w: &mut World, op: u64, text: &str) {
    let rev = w.snapshot::<CultureSnapshot>().unwrap().0;
    w.submit(RawCmd {
        target: CULTURE_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

fn snap(w: &World) -> &CultureView {
    &w.snapshot::<CultureSnapshot>().unwrap().1[&mw_runtime::BlockPos::new(0, 0, 0)]
}

fn hex(g: &Genome) -> String {
    bee_genome_bytes(g)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn make_bee(species: &str, work_a: &str, work_b: &str, identified: bool) -> Genome {
    let s = bee_schema();
    let mut genes = vec![Gene::pure(0); s.loci.len()];
    let sp = s.locus("species").unwrap();
    genes[sp] = Gene::pure(s.allele(sp, species).unwrap());
    let wk = s.locus("work").unwrap();
    genes[wk] = Gene {
        first: s.allele(wk, work_a).unwrap(),
        second: s.allele(wk, work_b).unwrap(),
    };
    Genome {
        genes,
        identified: if identified {
            (1 << s.loci.len()) - 1
        } else {
            0
        },
    }
}

#[test]
fn vat_constants_and_incubation_helpers_match_rules() {
    let c = vat_constants();
    assert_eq!(c.group_colony, 40);
    assert_eq!(c.colony_cap, 160);
    assert_eq!(c.base_power_w, 16);
    assert_eq!(c.shift_power_w, 8);
    assert_eq!(c.hand_time_x, 4);
    assert_eq!(c.incubate_ms, INCUBATE_MS);
    assert!(is_core_strain("base:strain_yeast"));
    assert!(!is_core_strain("base:strain_unknown"));
    let cost = incubation_cost(3);
    assert_eq!(cost.puree_quarters, 12);
    assert_eq!(cost.honey_quarters, 3);
    assert_eq!(tubes_done(1_000, 1_000 + 3 * INCUBATE_MS + 500), 3);
    assert_eq!(residue_micro(2), (120, 120));
}

#[test]
fn preview_matches_exact_offspring_distribution_and_sampling() {
    let s = bee_schema();
    let wk = s.locus("work").unwrap();
    let w70 = s.allele(wk, "work70").unwrap();
    let w100 = s.allele(wk, "work100").unwrap();

    // 杂合亲本 × 杂合亲本（work70 / work100）
    let mother = make_bee("field", "work70", "work100", true);
    let father = make_bee("field", "work70", "work100", true);
    let targets = [Target {
        locus: wk,
        want: Want::Expressed(w100),
    }];
    let prev = preview_cross(&mother, &father, &targets, false);
    let sum = summarize_preview(&prev);

    // 与真实孟德尔分布逐项比对。
    let mut match_weight = 0u32;
    let mut total_weight = 0u32;
    for (gene, weight) in offspring_dist(mother.genes[wk], father.genes[wk]) {
        let mut child = mother.clone();
        child.genes[wk] = gene;
        total_weight += weight;
        if child.expressed(s, wk) == w100 {
            match_weight += weight;
        }
    }
    let ratio = sum.ratio.expect("应可达");
    assert_eq!(
        ratio.num * u128::from(total_weight),
        ratio.den * u128::from(match_weight)
    );
    assert_eq!(
        sum.basis_points as u32,
        match_weight * 10_000 / total_weight
    );

    // 蒙特卡洛确定性取样验证实际孵化分布与预览概率一致（误差 < 3%）。
    let trials = 4_000u64;
    let mut hits = 0u64;
    for t in 0..trials {
        let mut rng = KeyedRoller {
            seed: 99,
            subject: 1,
            event: t,
        };
        let child = mw_genome::inherit(s, &mother, &father, &mut rng);
        if child.expressed(s, wk) == w100 {
            hits += 1;
        }
    }
    let expected_bp = i64::from(sum.basis_points);
    let actual_bp = (hits * 10_000 / trials) as i64;
    assert!(
        (actual_bp - expected_bp).abs() < 300,
        "actual={actual_bp}bp expected={expected_bp}bp"
    );

    // 十六进制便捷接口与未鉴定位点锁定。
    let from_hex = preview_cross_from_hex(
        &hex(&mother),
        &hex(&father),
        &[("work", "work100", true)],
        false,
    )
    .unwrap();
    assert_eq!(from_hex, prev);
    let unid = make_bee("field", "work70", "work100", false);
    assert!(matches!(
        preview_cross(&unid, &father, &targets, false),
        Preview::Locked(loci) if loci == vec![wk]
    ));
    let impossible = [Target {
        locus: wk,
        want: Want::Expressed(s.allele(wk, "work130").unwrap()),
    }];
    assert!(matches!(
        preview_cross(&mother, &father, &impossible, false),
        Preview::Unreachable {
            needs_more_generations: false
        }
    ));
    let _ = w70;
}

#[test]
fn culture_pipeline_milestones_persist_across_reload() {
    let mut w = world();
    let base_bee = make_bee("field", "work100", "work100", true);
    let target_bee = make_bee("shade", "work70", "work70", true);
    let bhex = hex(&base_bee);
    let thex = hex(&target_bee);

    run(&mut w, 1, "place 0 0 0");
    w.advance(1).unwrap();
    let mut names = mw_mod_culture::PART_BLOCKS.to_vec();
    names.resize(24, "other");
    run(&mut w, 100, &format!("world 0 0 0 0 {}", names.join(" ")));
    run(&mut w, 2, "inoculate 0 0 0 yeast");
    run(&mut w, 3, "stock 0 0 0 fruit_puree 40");
    run(&mut w, 4, "stock 0 0 0 fluid_extract 4");
    run(&mut w, 5, "stock 0 0 0 culture_medium 4");
    run(&mut w, 6, "stock 0 0 0 acclimation_temp 16");
    run(&mut w, 7, &format!("sample 0 0 0 {bhex} work"));
    w.advance(180_000).unwrap();

    assert!(snap(&w).milestones.cultured);
    assert!(snap(&w).milestones.sampled);
    assert!(snap(&w).milestones.archived);
    assert_eq!(snap(&w).bank_loci_covered, 1);
    assert!(!snap(&w).milestones.pipeline_complete());

    run(&mut w, 8, &format!("inject 0 0 0 {thex} work work100"));
    w.advance(60_000).unwrap();
    assert!(snap(&w).milestones.injected);

    run(&mut w, 9, &format!("acclimate 0 0 0 {thex} temp_tol"));
    w.advance(4 * 600_000).unwrap();
    assert!(snap(&w).milestones.acclimated);
    assert!(snap(&w).milestones.pipeline_complete());

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut w2 = world();
    w2.load(&mut store).unwrap();
    assert_eq!(w2.digest(), w.digest());
    assert!(snap(&w2).milestones.pipeline_complete());
    assert_eq!(snap(&w2).bank_loci_covered, 1);
}
