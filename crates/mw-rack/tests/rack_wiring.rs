//! 跨模块接线与不变量测试：目录校验、叠放切分、汇总上限、半效与饱和、确定性。

use std::collections::BTreeMap;

use mw_rack::{
    stack_of, Appliance, Cabinet, Catalog, CatalogError, Effect, Row, Slot, Software, Source,
    Stack, Tier, Totals, CHASSIS_POWER, CPU_POWER, MAX_CACHE_KINDS, MAX_HEIGHT, MAX_INDEX_POINTS,
    MEMORY_POWER, SLOTS_PER_BLOCK,
};

fn app(id: &str, power: u32, effects: &[(Effect, u32)]) -> Appliance {
    Appliance {
        id: id.into(),
        power,
        effects: effects.to_vec(),
    }
}

fn soft(id: &str, rows: &[(Effect, Source, [u32; 3])]) -> Software {
    let rows = rows
        .iter()
        .map(|&(effect, source, values)| Row {
            effect,
            source,
            values,
        })
        .collect();
    Software {
        id: id.into(),
        rows,
    }
}

fn srv(cpu: Option<Tier>, memory: Option<Tier>, id: Option<&str>) -> Slot {
    Slot::Server {
        cpu,
        memory,
        software: id.map(str::to_owned),
    }
}

fn cab(slots: impl Into<Vec<Slot>>, full: bool) -> Cabinet {
    Cabinet {
        slots: slots.into(),
        full,
    }
}

fn unit(id: &str) -> Slot {
    Slot::Appliance(id.into())
}

#[test]
fn empty_catalog_and_builtin_sorted_integrity() {
    let empty = Catalog::new();
    assert_eq!(empty.appliances().count(), 0);
    assert_eq!(empty.all_software().count(), 0);
    let r = [cab([unit("base:index_unit")], true)];
    assert_eq!(Totals::of(&empty, &r), Totals::default());

    let b = Catalog::builtin();
    let app_ids: Vec<&str> = b.appliances().map(|a| a.id.as_str()).collect();
    let soft_ids: Vec<&str> = b.all_software().map(|s| s.id.as_str()).collect();
    assert!(!app_ids.is_empty() && !soft_ids.is_empty());
    assert!(app_ids.windows(2).all(|w| w[0] < w[1]));
    assert!(soft_ids.windows(2).all(|w| w[0] < w[1]));
    assert!(app_ids
        .iter()
        .all(|id| id.starts_with("base:") && b.appliance(id).is_some()));
    assert!(soft_ids
        .iter()
        .all(|id| id.starts_with("base:") && b.software(id).is_some()));
}

#[test]
fn catalog_rejects_bad_ids_duplicates_and_repeated_effects() {
    let mut c = Catalog::new();
    for bad in ["", ":", "mod:", ":item", "plain"] {
        assert_eq!(
            c.add_appliance(app(bad, 1, &[])),
            Err(CatalogError::BadId(bad.into()))
        );
        assert_eq!(
            c.add_software(soft(bad, &[])),
            Err(CatalogError::BadId(bad.into()))
        );
    }

    c.add_appliance(app("mod:shared", 4, &[(Effect::Units, 2)]))
        .unwrap();
    let row = (Effect::Slots, Source::Memory, [1, 2, 3]);
    c.add_software(soft("mod:shared", &[row])).unwrap();
    assert_eq!(c.appliance("mod:shared").map(|a| a.power), Some(4));
    assert_eq!(c.software("mod:shared").map(|s| s.rows.len()), Some(1));

    let dup_err = CatalogError::Duplicate("mod:shared".into());
    assert_eq!(
        c.add_appliance(app("mod:shared", 9, &[])),
        Err(dup_err.clone())
    );
    assert_eq!(c.add_software(soft("mod:shared", &[])), Err(dup_err));

    let dup_soft = soft(
        "mod:dup_eff",
        &[
            (Effect::CacheKinds, Source::Memory, [1, 2, 3]),
            (Effect::CacheKinds, Source::Cpu, [4, 5, 6]),
        ],
    );
    let rep_err = CatalogError::RepeatedEffect("mod:dup_eff".into());
    assert_eq!(c.add_software(dup_soft), Err(rep_err));

    for (err, needle) in [
        (CatalogError::BadId("x".into()), "x"),
        (CatalogError::Duplicate("m:d".into()), "m:d"),
        (CatalogError::RepeatedEffect("m:r".into()), "m:r"),
    ] {
        let msg = err.to_string();
        assert!(!msg.is_empty() && msg.contains(needle));
    }
}

#[test]
fn partial_server_draws_power_without_effects() {
    let c = Catalog::builtin();
    let sched = Some("base:order_scheduler");
    let cases = [
        (srv(None, None, None), CHASSIS_POWER),
        (
            srv(Some(Tier::Two), None, sched),
            CHASSIS_POWER + CPU_POWER[Tier::Two.index()],
        ),
        (
            srv(None, Some(Tier::Three), sched),
            CHASSIS_POWER + MEMORY_POWER[Tier::Three.index()],
        ),
        (
            srv(Some(Tier::One), Some(Tier::One), None),
            CHASSIS_POWER + CPU_POWER[0] + MEMORY_POWER[0],
        ),
    ];
    for (slot, power) in cases {
        let got = Totals::of(&c, &[cab([slot], true)]);
        assert_eq!(
            got,
            Totals {
                power,
                ..Totals::default()
            }
        );
    }
    assert_eq!(Tier::default(), Tier::One);
    assert!(Tier::One < Tier::Two && Tier::Two < Tier::Three);
    assert!(CPU_POWER.windows(2).all(|w| w[0] < w[1]));
    assert!(MEMORY_POWER.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn best_of_tie_breaking_and_zero_guard() {
    use Effect::{
        CameraFeeds, CameraFps, ForecastEveryTicks, ForecastMinutes, GridReactTicks, GridRules,
    };
    let mut c = Catalog::builtin();
    for a in [
        app("mod:z_cam", 2, &[(CameraFeeds, 0), (CameraFps, 60)]),
        app("mod:z_grid", 2, &[(GridRules, 0), (GridReactTicks, 1)]),
        app(
            "mod:z_fc",
            2,
            &[(ForecastMinutes, 0), (ForecastEveryTicks, 5)],
        ),
        app("mod:c_slow", 4, &[(CameraFeeds, 8), (CameraFps, 2)]),
        app("mod:c_fast", 4, &[(CameraFeeds, 8), (CameraFps, 10)]),
    ] {
        c.add_appliance(a).unwrap();
    }
    let s = [
        unit("mod:z_cam"),
        unit("mod:z_grid"),
        unit("mod:z_fc"),
        unit("mod:c_slow"),
        unit("mod:c_fast"),
        srv(Some(Tier::Three), Some(Tier::Two), Some("base:forecaster")),
        srv(Some(Tier::One), Some(Tier::Two), Some("base:forecaster")),
        srv(
            Some(Tier::Two),
            Some(Tier::Two),
            Some("base:load_scheduler"),
        ),
    ];
    let mut rev = s.clone();
    rev.reverse();
    let fwd = Totals::of(&c, &[cab(s, true)]);
    assert_eq!(fwd, Totals::of(&c, &[cab(rev, true)]));
    assert_eq!((fwd.camera_feeds, fwd.camera_fps), (8, 10));
    assert_eq!((fwd.forecast_minutes, fwd.forecast_every_ticks), (5, 10));
    assert_eq!((fwd.grid_rules, fwd.grid_react_ticks), (8, 5));
}

#[test]
fn unpowered_halves_per_cabinet_before_summing() {
    let c = Catalog::builtin();
    let u = || unit("base:process_unit_1");
    let t_split = Totals::of(&c, &[cab([u()], false), cab([u()], false)]);
    let t_merged = Totals::of(&c, &[cab([u(), u()], false)]);
    assert_eq!((t_split.slots, t_merged.slots), (0, 1));
    assert_eq!(t_split.power, t_merged.power);

    let full_4 = cab(
        [srv(
            Some(Tier::One),
            Some(Tier::One),
            Some("base:load_scheduler"),
        )],
        true,
    );
    let half_8 = cab(
        [srv(
            Some(Tier::Two),
            Some(Tier::Two),
            Some("base:load_scheduler"),
        )],
        false,
    );
    let tied = Totals::of(&c, [&full_4, &half_8]);
    assert_eq!(tied, Totals::of(&c, [&half_8, &full_4]));
    assert_eq!((tied.grid_rules, tied.grid_react_ticks), (4, 5));

    // 1 路监控减半为 0，不应泄漏副值 fps。
    let mut custom = Catalog::new();
    let eff = &[(Effect::CameraFeeds, 1), (Effect::CameraFps, 30)];
    custom.add_appliance(app("mod:one_cam", 1, eff)).unwrap();
    let cam = Totals::of(&custom, &[cab([unit("mod:one_cam")], false)]);
    assert_eq!((cam.camera_feeds, cam.camera_fps), (0, 0));
}

#[test]
fn saturating_totals_and_global_caps() {
    let mut c = Catalog::new();
    let eff = &[
        (Effect::Units, u32::MAX),
        (Effect::Slots, u32::MAX),
        (Effect::IndexPoints, u32::MAX),
        (Effect::CacheKinds, u32::MAX),
    ];
    c.add_appliance(app("mod:huge", u32::MAX, eff)).unwrap();
    let racks = [cab([unit("mod:huge")], true), cab([unit("mod:huge")], true)];
    let t = Totals::of(&c, &racks);
    assert_eq!((t.units, t.slots, t.power), (u32::MAX, u32::MAX, u32::MAX));
    assert_eq!(
        (t.index_points, t.cache_kinds),
        (MAX_INDEX_POINTS, MAX_CACHE_KINDS)
    );
}

#[test]
fn stack_partition_conserves_blocks_and_totals() {
    assert_eq!(stack_of(0, 0), None);
    for run in 1..=10 {
        let mut groups: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        for i in 0..run {
            let Stack { base, height } = stack_of(run, i).expect("in range");
            assert!((1..=MAX_HEIGHT).contains(&height));
            assert!(base <= i && i < base + height && base + height <= run);
            let entry = groups.entry(base).or_insert((height, 0));
            assert_eq!(entry.0, height);
            entry.1 += 1;
        }
        let blocks: usize = groups
            .values()
            .map(|&(h, n)| {
                assert_eq!(h, n);
                h
            })
            .sum();
        assert_eq!(blocks * SLOTS_PER_BLOCK, run * SLOTS_PER_BLOCK);
    }

    let c = Catalog::builtin();
    let cols: [[Slot; SLOTS_PER_BLOCK]; 4] = [
        [unit("base:process_unit_1"), Slot::Empty],
        [unit("base:process_unit_2"), Slot::Empty],
        [unit("base:index_unit"), Slot::Empty],
        [unit("base:cache_unit"), Slot::Empty],
    ];
    let mut by_base: BTreeMap<usize, Vec<Slot>> = BTreeMap::new();
    for (i, pair) in cols.iter().enumerate() {
        let st = stack_of(cols.len(), i).unwrap();
        by_base
            .entry(st.base)
            .or_default()
            .extend(pair.iter().cloned());
    }
    let cabinets: Vec<Cabinet> = by_base.into_values().map(|s| cab(s, true)).collect();
    assert_eq!(cabinets.len(), 2);
    let t = Totals::of(&c, &cabinets);
    assert_eq!((t.slots, t.index_points, t.cache_kinds), (3, 2, 8));
    assert_eq!(t.power, 3 + 5 + 6 + 5);
}
