//! 命令行参数转成要跑的配置清单。

use super::case::{Case, Toggle};
use super::world_view::WorldView;
use mw_graphics::voxel::pack::Tier;
use std::ffi::OsString;

const DEFAULT_RADIUS: usize = 9;
const MAX_RADIUS: usize = 32;
const DEFAULT_SIZE: [u32; 2] = [1920, 1080];
/// 未指定尺寸时，整套测试跑 2K 和 4K。
const MATRIX_SIZES: [[u32; 2]; 2] = [[2560, 1440], [3840, 2160]];
const MATRIX_SCALES: [f32; 3] = [1., 0.67, 0.5];

pub(super) struct Plan {
    pub cases: Vec<Case>,
    /// 整条路线走几遍。每遍各算一个中位数，几遍之间的差就是波动。
    pub rounds: usize,
    /// 每个机位每遍采样多少帧。
    pub samples: usize,
    /// 视距，单位区块。
    pub radius: i32,
    /// 对齐游戏的区块分环、竖直视距和镜头。留空沿用历史机位配置。
    pub world_view: Option<WorldView>,
    /// 只跑这些机位；空为全部。
    pub only: Vec<String>,
}

impl Plan {
    pub fn parse(args: &[OsString]) -> Result<Self, String> {
        let has = |key: &str| args.iter().any(|v| v == key);
        let value = |key: &str| {
            let i = args.iter().position(|v| v == key)?;
            Some(args.get(i + 1).map(|v| v.to_string_lossy().into_owned()))
        };
        let number = |key: &str, default: usize| match value(key) {
            None => Ok(default),
            Some(v) => v
                .and_then(|v| v.parse().ok())
                .filter(|n| *n > 0)
                .ok_or(format!("{key} 后面要跟一个正整数")),
        };
        let only = match value("--stations") {
            None => Vec::new(),
            Some(v) => v
                .ok_or("--stations 后面要跟机位名，用逗号隔开")?
                .split(',')
                .map(str::to_owned)
                .collect(),
        };
        let matrix = has("--matrix");
        let quick = matrix && has("--quick");
        let tier = [
            ("--top", Tier::Top),
            ("--high", Tier::High),
            ("--medium", Tier::Medium),
            ("--low", Tier::Low),
        ]
        .into_iter()
        .find_map(|(key, tier)| has(key).then_some(tier));
        let world_view = has("--world-view");
        if world_view && (matrix || tier.is_some() || has("--glow") || has("--toggles")) {
            return Err(
                "--world-view 只测基础档，请去掉光影档位、--glow、--matrix 和 --toggles".into(),
            );
        }
        let size = value("--size")
            .map(|v| {
                v.as_deref()
                    .and_then(parse_size)
                    .ok_or("--size 的格式应为 宽x高，如 1920x1080")
            })
            .transpose()?;
        let cases = if matrix {
            let sizes = size
                .as_ref()
                .map_or(MATRIX_SIZES.as_slice(), std::slice::from_ref);
            matrix_cases(quick, sizes, tier, !has("--general-only"))
        } else {
            let size = size.unwrap_or(DEFAULT_SIZE);
            let tier = tier.unwrap_or(Tier::Baseline);
            let base = Case::new(size, tier, 1., has("--glow"));
            let mut cases = vec![base.clone()];
            if has("--toggles") {
                cases.extend(toggled(&base));
            }
            cases
        };
        let radius = number("--radius", DEFAULT_RADIUS)?;
        if radius > MAX_RADIUS {
            return Err(format!("--radius 最大 {MAX_RADIUS}"));
        }
        let radius = (if world_view { radius.max(2) } else { radius }) as i32;
        Ok(Self {
            radius,
            world_view: world_view.then(|| WorldView::new(radius)),
            cases,
            rounds: number(
                "--rounds",
                match (matrix, quick) {
                    (_, true) => 2,
                    (true, _) => 4,
                    _ => 5,
                },
            )?,
            samples: number("--samples", if matrix { 24 } else { 48 })?,
            only,
        })
    }
}

fn toggled(base: &Case) -> impl Iterator<Item = Case> + '_ {
    Toggle::ALL
        .into_iter()
        .filter(|t| t.applies(base.tier, base.glow))
        .map(|t| base.with(t))
}

/// 各尺寸、各档位、各渲染比例与单项开关。默认加测自研超分，游戏测试页传 `--general-only` 关闭对照。
/// `quick` 只留日常会用的组合：最低档原生，低档以上原生与 67%。
fn matrix_cases(quick: bool, sizes: &[[u32; 2]], only: Option<Tier>, compare: bool) -> Vec<Case> {
    let mut cases = Vec::new();
    for tier in [
        Tier::Baseline,
        Tier::Low,
        Tier::Medium,
        Tier::High,
        Tier::Top,
    ] {
        if only.is_some_and(|wanted| tier != wanted) {
            continue;
        }
        let fancy = tier.layered();
        let scales: &[f32] = match (quick, fancy) {
            (false, _) => &MATRIX_SCALES,
            (true, true) => &MATRIX_SCALES[..2],
            (true, false) => &MATRIX_SCALES[..1],
        };
        for &size in sizes {
            for &scale in scales {
                let case = Case::new(size, tier, scale, fancy);
                // 单独测低档以上的某一档时也量自研算法的原生时域抗锯齿，保留不抗锯齿的对照。
                if compare && fancy && (scale < 1. || only.is_some()) {
                    cases.push(case.clone());
                    cases.push(case.own_upscale());
                } else {
                    cases.push(case);
                }
            }
            if fancy && !quick {
                cases.extend(toggled(&Case::new(size, tier, 1., true)));
            }
        }
    }
    cases
}

fn parse_size(text: &str) -> Option<[u32; 2]> {
    let (w, h) = text.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    (w > 0 && h > 0).then_some([w, h])
}

#[cfg(test)]
mod tests {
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
}
