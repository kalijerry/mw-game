//! `--plan 物品`：只打印这样东西的做法树，不跑。

use crate::tree;
use mw_autoplay::bot::Bot;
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
    tree::plan(&bot, item, 0);
    Ok(())
}
