//! 电气时代里程碑规划回归校验（单次建表检查 `FACTORY_GOALS` 电气段与已知断点）。
//!
//! 构造完整 `Bot` 耗时约 60 秒，默认标记 `#[ignore]` 避免拖慢日常单测；
//! 排查规划断链时运行：
//! `cargo test --manifest-path client/Cargo.toml -p mw-autoplay --test electric_milestones -- --ignored --nocapture`

use mw_autoplay::bot::Bot;
use mw_autoplay::goals_factory::FACTORY_GOALS;
use mw_stream::StreamConfig;

/// 当前已知仅由整座厂产线产出、尚未进入 `Book` 可达来源表的电气时代断点。
const KNOWN_PLANT_ONLY_BREAKPOINTS: &[(&str, &str)] = &[
    ("transformer_t4", "transformer_unit"),
    ("foil_aluminum", "foil_aluminum"),
];

#[test]
#[ignore = "spawns full Bot (~60s in debug); run explicitly with --ignored"]
fn electric_factory_goals_have_finite_plan_and_known_breakpoints_stay_documented() {
    let dir = std::env::temp_dir().join("mw-autoplay-6063-electric-check");
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 3,
        ..StreamConfig::default()
    };
    let bot = Bot::spawn(&dir, 2026, cfg).expect("spawn bot");

    for goal in FACTORY_GOALS.iter().filter(|g| g.era == "电气") {
        for &(item, _) in goal.items {
            assert!(
                bot.items.id(item).is_some(),
                "goal {} references unknown item {item}",
                goal.name
            );
            assert!(
                !bot.book.ways(item).is_empty(),
                "goal {} item {item} has no source ways",
                goal.name
            );
            let cost = bot.book.cost(item);
            assert!(
                cost.is_finite(),
                "goal {} item {item} has non-finite plan cost ({cost})",
                goal.name
            );
        }
    }

    for &(item, missing) in KNOWN_PLANT_ONLY_BREAKPOINTS {
        assert!(
            bot.items.id(item).is_some(),
            "known breakpoint item {item} missing from registry"
        );
        println!(
            "KNOWN_BREAKPOINT {item}: ways={}, cost={}, expected_missing={missing}",
            bot.book.ways(item).len(),
            bot.book.cost(item)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
