use super::*;

fn plan(text: &str) -> Result<Plan, String> {
    let args: Vec<_> = text.split_whitespace().map(OsString::from).collect();
    Plan::parse(&args)
}

#[test]
fn world_view_is_opt_in_and_follows_the_game_camera() {
    assert!(plan("--radius 32").unwrap().world_view.is_none());
    let p = plan("--world-view --radius 32").unwrap();
    let view = p.world_view.unwrap();
    assert_eq!((p.radius, view.stream.radius_v), (32, 6));
    assert_eq!((view.fov, view.far), (75., 768.));
    assert_eq!(view.stream.lod, mw_stream::rings_for(32, 10));
    let small = plan("--world-view --radius 6").unwrap().world_view.unwrap();
    assert_eq!(small.far, 220.);
    assert!(small.stream.lod.is_empty());
}

#[test]
fn world_view_only_measures_the_baseline() {
    for flag in [
        "--matrix",
        "--low",
        "--medium",
        "--high",
        "--top",
        "--glow",
        "--toggles",
    ] {
        assert!(plan(&format!("--world-view {flag}")).is_err(), "{flag}");
        assert!(plan(flag).is_ok(), "{flag}");
    }
    assert!(plan("--fast-raster --world-view --radius 32 --size 2560x1440").is_ok());
}

#[test]
fn size_needs_two_positive_numbers() {
    assert_eq!(parse_size("2560x1440"), Some([2560, 1440]));
    assert_eq!(parse_size("0x1440"), None);
    assert_eq!(parse_size("2560"), None);
    assert!(plan("--size abc").is_err() && plan("--size").is_err());
    assert!(plan("--matrix --size 0x1080").is_err());
    assert!(plan("--matrix --quick --size").is_err());
}

#[test]
fn explicit_size_limits_the_matrix_to_one_resolution() {
    let full = plan("--matrix --size 1920x1080").unwrap();
    assert!(full.cases.iter().all(|c| c.size == [1920, 1080]));
    assert_eq!(full.cases.len() * 2, plan("--matrix").unwrap().cases.len());
    let quick = plan("--matrix --quick --size 1920x1080").unwrap();
    let keys: Vec<_> = quick.cases.iter().map(Case::key).collect();
    assert_eq!(keys.len(), 13);
    for key in ["1920x1080/high+glow", "1920x1080/high+glow/67%/own"] {
        assert!(keys.iter().any(|k| k == key));
    }
    assert_eq!(plan("").unwrap().cases[0].size, [1920, 1080]);
    assert_eq!(plan("--size 1280x720").unwrap().cases[0].size, [1280, 720]);
}

#[test]
fn matrix_can_isolate_the_top_tier_with_and_without_toggles() {
    let full = plan("--matrix --top --size 1920x1080").unwrap();
    let all = plan("--matrix --size 1920x1080").unwrap();
    let top: Vec<_> = all
        .cases
        .into_iter()
        .filter(|c| c.tier == Tier::Top)
        .collect();
    let without_aa: Vec<_> = full
        .cases
        .iter()
        .filter(|c| c.scale < 1. || !c.own)
        .cloned()
        .collect();
    assert_eq!(without_aa, top);
    assert_eq!(full.cases.len(), top.len() + 1);
    assert!(top.iter().any(|c| c.off == Some(Toggle::Shadow)));
    assert!(top.iter().any(|c| c.key() == "1920x1080/top+glow/50%/own"));

    let quick = plan("--matrix --size 1920x1080 --top --quick").unwrap();
    let keys: Vec<_> = quick.cases.iter().map(Case::key).collect();
    assert_eq!(
        keys,
        [
            "1920x1080/top+glow",
            "1920x1080/top+glow/100%/own",
            "1920x1080/top+glow/67%",
            "1920x1080/top+glow/67%/own",
        ]
    );
    assert_eq!(plan("--matrix --quick --low").unwrap().cases.len(), 8);
    assert_eq!(plan("--matrix --quick --high").unwrap().cases.len(), 8);
}

#[test]
fn matrix_covers_sizes_tiers_and_scales_without_repeats() {
    let p = plan("--matrix").unwrap();
    let page = plan("--matrix --general-only").unwrap();
    assert!(page.cases.iter().eq(p.cases.iter().filter(|c| !c.own)));
    let mut keys: Vec<_> = p.cases.iter().map(Case::key).collect();
    assert_eq!(keys.iter().filter(|k| !k.contains("no_")).count(), 46);
    assert!(keys.contains(&"3840x2160/top+glow/67%/own".to_owned()));
    assert!(keys.contains(&"3840x2160/high+glow/no_shadow".to_owned()));
    assert!(
        !keys.iter().any(|k| k.contains("no_msaa")),
        "低档以上固定单采样"
    );
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), p.cases.len(), "配置名不能重复，对比按它配对");
}

#[test]
fn quick_matrix_skips_toggles_and_runs_fewer_rounds() {
    let p = plan("--matrix --quick").unwrap();
    let page = plan("--matrix --general-only --quick").unwrap();
    assert!(page.cases.iter().eq(p.cases.iter().filter(|c| !c.own)));
    assert_eq!((p.cases.len(), p.rounds), (26, 2));
    assert!(p.cases.iter().all(|c| c.off.is_none()));
}

#[test]
fn toggles_follow_the_tier() {
    let count = |t: &str| plan(t).unwrap().cases.len();
    assert_eq!(count("--high --glow"), 1);
    assert!(count("--high --glow --toggles") > count("--toggles"));
    assert!(plan("--rounds 0").is_err());
    assert_eq!(plan("--radius 6").unwrap().radius, 6);
    assert!(plan("--radius 99").is_err());
}

#[test]
fn occlusion_compare_runs_one_config_off_then_on() {
    let p = plan("--occlusion-compare --top --size 2560x1369").unwrap();
    let keys: Vec<_> = p.cases.iter().map(|c| c.key()).collect();
    assert!(
        p.compare && keys == ["2560x1369/top", "2560x1369/top/cull"],
        "{keys:?}"
    );
    assert!(plan("--occlusion").unwrap().cases.iter().all(|c| c.cull));
    assert!(plan("--occlusion-compare --matrix").is_err());
}
