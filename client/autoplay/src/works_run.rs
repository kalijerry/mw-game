//! 命令行的 `--works`：逐项建厂，写出结果。

use crate::cli::{with_temp_dir, Opts};
use mw_autoplay::bot::Bot;
use mw_stream::StreamConfig;

/// 建厂跑法：逗号分开的几项，每项开一个超平坦世界。
pub(crate) fn run_works(opts: &Opts, names: &str) -> Result<(), String> {
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 3,
        ..StreamConfig::default()
    };
    let mut done = Vec::new();
    for (i, name) in names.split(',').enumerate() {
        done.push(with_temp_dir(opts.seed, i as u32, |dir| {
            // 建厂先不管地形：超平坦世界。
            let mut spec = mw_local_host::NewWorldSpec::new(opts.seed);
            spec.preset = "flat".into();
            // 名字以 `light_` 打头的项开轻量版世界。
            if name.starts_with("light_") {
                spec.edition = mw_packs::Edition::Light;
            }
            mw_local_host::create(dir, &spec)?;
            let mut bot = Bot::spawn(dir, opts.seed, cfg.clone())?;
            bot.diary.loud = opts.loud;
            bot.set_rate(opts.rate);
            if opts.peaceful {
                bot.peaceful()?;
            }
            bot.run_work(name, opts.seed)
        })?);
    }
    if let Some(path) = &opts.json_out {
        let json = mw_autoplay::works::to_json(opts.seed, &done);
        std::fs::write(path, json).map_err(|e| format!("{}：{e}", path.display()))?;
    }
    match done.iter().find_map(|o| o.stuck.clone()) {
        Some(why) => Err(why),
        None => Ok(()),
    }
}
