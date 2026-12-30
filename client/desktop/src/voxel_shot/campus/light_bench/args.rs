//! 面板厂离屏基准的参数。

use mw_graphics::Quality;
use std::{ffi::OsString, path::PathBuf};

pub(super) const STATIONS: [&str; 4] = ["steppers", "litho_room", "walk", "aerial"];

pub(super) struct Plan {
    pub out: PathBuf,
    pub campus: PathBuf,
    pub stations: Vec<String>,
    pub size: [u32; 2],
    pub warmup: u32,
    pub samples: u32,
    pub rounds: u32,
    pub scale: f32,
    pub compat: bool,
}

impl Plan {
    pub fn parse(args: &[OsString]) -> Result<Self, String> {
        let mut next = args.iter();
        let mut plan = Self {
            out: PathBuf::new(),
            campus: PathBuf::new(),
            stations: STATIONS.map(str::to_owned).into(),
            size: [1920, 1080],
            warmup: 24,
            samples: 120,
            rounds: 3,
            scale: 1.,
            compat: false,
        };
        let mut seen = std::collections::BTreeSet::new();
        while let Some(option) = next.next() {
            let key = option.to_str().ok_or("参数名不是有效文字")?;
            if !seen.insert(key) {
                return Err(format!("参数重复：{key}"));
            }
            if key == "--compat" {
                plan.compat = true;
                continue;
            }
            let value = next
                .next()
                .filter(|v| !v.is_empty() && !v.to_string_lossy().starts_with("--"))
                .ok_or_else(|| format!("{key} 需要参数值"))?;
            let string = || value.to_str().ok_or_else(|| format!("{key} 需要有效文字"));
            let bounded = |max| {
                string()?
                    .parse::<u32>()
                    .ok()
                    .filter(|n| (1..=max).contains(n))
                    .ok_or_else(|| format!("{key} 需要 1 到 {max} 之间的整数"))
            };
            match key {
                "--gpu-light-bench" => plan.out = PathBuf::from(value),
                "--campus" => plan.campus = PathBuf::from(value),
                "--size" => {
                    plan.size = size(string()?).ok_or("--size 需要 宽x高，尺寸为 2 到 8192")?;
                }
                "--scale" => {
                    plan.scale = string()?
                        .parse()
                        .ok()
                        .filter(|n| (Quality::MIN_SCALE..=1.).contains(n))
                        .ok_or("--scale 需要 0.33 到 1 之间的比例")?;
                }
                "--stations" => {
                    plan.stations.clear();
                    for station in string()?.split(',') {
                        if !STATIONS.contains(&station)
                            || plan.stations.iter().any(|name| name == station)
                        {
                            return Err(format!("未知或重复机位：{station}"));
                        }
                        plan.stations.push(station.to_owned());
                    }
                }
                "--warmup" => plan.warmup = bounded(900)?,
                "--samples" => plan.samples = bounded(3600)?,
                "--rounds" => plan.rounds = bounded(30)?,
                _ => return Err(format!("打光基准不支持参数 {key}")),
            }
        }
        if plan.out.as_os_str().is_empty() || plan.campus.as_os_str().is_empty() {
            return Err("用法：--gpu-light-bench 输出目录 --campus 面板厂存档目录".into());
        }
        if plan.samples * plan.rounds > 1200 {
            return Err("--samples 与 --rounds 的乘积至多 1200".into());
        }
        Ok(plan)
    }
}

fn size(text: &str) -> Option<[u32; 2]> {
    let (w, h) = text.split_once('x')?;
    let [w, h] = [w.parse().ok()?, h.parse().ok()?];
    ((2..=8192).contains(&w) && (2..=8192).contains(&h)).then_some([w, h])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(extra: &[&str]) -> Result<Plan, String> {
        Plan::parse(
            &["--gpu-light-bench", "out", "--campus", "display"]
                .into_iter()
                .chain(extra.iter().copied())
                .map(OsString::from)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn defaults_and_bad_inputs() {
        let default = plan(&[]).unwrap();
        assert_eq!(default.stations, STATIONS);
        assert_eq!(default.size, [1920, 1080]);
        for args in [
            &["--samples", "0"][..],
            &["--warmup", "--compat"],
            &["--scale", "NaN"],
            &["--size", "1x400"],
            &["--stations", "walk,aerial,walk"],
            &["--stations", "walk,typo"],
            &["--rounds", "1", "--rounds", "2"],
        ] {
            assert!(plan(args).is_err(), "{args:?}");
        }
    }
}
