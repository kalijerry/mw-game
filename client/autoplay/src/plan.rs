//! `--plan 物品`：只打印这样东西的做法树，不跑。
//!
//! 当来源表 `bot.book` 给出有限耗时时复用 [`tree::plan`]；若遇到缺来源或整条路径无解，
//! 完整版会进一步读取 `mw_play::source_book` 里的整厂工序（`ui.source.plant`）补齐展示。

use crate::tree;
use mw_autoplay::bot::Bot;
use mw_autoplay::plan_plant::format_plan_with_plants;
use mw_stream::StreamConfig;
use std::path::Path;

pub(crate) fn run_plan(
    dir: &Path,
    seed: i64,
    item: &str,
    light: bool,
    sky: bool,
) -> Result<(), String> {
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 3,
        ..StreamConfig::default()
    };
    let bot = if sky {
        Bot::spawn_sky(dir, seed, cfg)?
    } else if light {
        Bot::spawn_light(dir, seed, cfg)?
    } else {
        Bot::spawn(dir, seed, cfg)?
    };
    if light || sky || bot.book.cost(item).is_finite() {
        tree::plan(&bot, item, 0);
    } else {
        let sources = mw_play::source_book(&bot.items, bot.game.recipes());
        print!("{}", format_plan_with_plants(&bot, &sources, item));
    }
    Ok(())
}
