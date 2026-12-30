//! 电气时代里程碑、整厂来源与规划树回归校验（单次建表）。
//!
//! 构造完整 `Bot` 耗时约 60 秒，默认标记 `#[ignore]` 避免拖慢日常单测；
//! 排查规划断链时运行：
//! `cargo test --manifest-path client/Cargo.toml -p mw-autoplay --test electric_milestones -- --ignored --nocapture`

// 直接复用命令行的整厂规划格式化代码，这里也会包含模块内的单测。
#[path = "../src/plan/plant.rs"]
mod plant;

use mw_autoplay::bot::Bot;
use mw_autoplay::goals_factory::FACTORY_GOALS;
use mw_items::source::Way;
use mw_stream::StreamConfig;

#[test]
#[ignore = "spawns full Bot (~60s in debug); run explicitly with --ignored"]
fn electric_factory_goals_and_plant_plans_use_live_sources() {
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

    let sources = mw_play::source_book(&bot.items, bot.game.recipes());
    for (target, plant_product, station, input, quantity) in [
        (
            "transformer_t4",
            "transformer_unit",
            "xfmr_test_bench_t4",
            "transformer_filled",
            2,
        ),
        (
            "foil_aluminum",
            "foil_aluminum",
            "alum_foil_mill_t4",
            "ingot_aluminum",
            1,
        ),
    ] {
        assert!(bot.items.id(target).is_some(), "unknown target {target}");
        let source = sources
            .of(plant_product)
            .iter()
            .find(|source| {
                source.way == Way::Plant
                    && source.note == "ui.source.plant"
                    && source.needs.last().is_some_and(|key| key == station)
            })
            .unwrap_or_else(|| panic!("{plant_product} has no plant source at {station}"));
        assert!(
            source.needs[..source.needs.len() - 1]
                .iter()
                .map(String::as_str)
                .eq(std::iter::repeat_n(input, quantity)),
            "unexpected inputs for {plant_product} at {station}: {:?}",
            source.needs
        );

        let plan = plant::format_plan_with_plants(&bot, &sources, target);
        let (assembly, indent) = if target == plant_product {
            ("", "")
        } else {
            ("\n  ×1\n", "  ")
        };
        let plant_step = format!(
            "{assembly}{indent}{plant_product}（整厂工序）← Plant(\"{station}\")\n{indent}  ×{quantity}\n{indent}  {input}"
        );
        let input_suffix = if assembly.is_empty() {
            plan.strip_prefix(plant_step.as_str())
        } else {
            plan.split_once(plant_step.as_str()).map(|(_, suffix)| suffix)
        };
        assert!(plan.starts_with(format!("{target}（").as_str()), "{plan}");
        assert!(
            input_suffix.is_some_and(|suffix| suffix.starts_with(['（', '：'])),
            "{plan}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
