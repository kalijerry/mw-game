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
    /// 同一配置关、开遮挡剔除各测一遍，并核对两边画面。
    pub compare: bool,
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
            ("--cinema", Tier::Cinema),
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
        let compare = has("--occlusion-compare");
        if compare && (matrix || has("--toggles")) {
            return Err("--occlusion-compare 只对一种配置，请去掉 --matrix 和 --toggles".into());
        }
        let mut cases = cases;
        if compare {
            let off = cases[0].clone();
            cases = vec![off.clone(), off.culled()];
        } else if has("--occlusion") {
            cases.iter_mut().for_each(|c| c.cull = true);
        }
        let radius = number("--radius", DEFAULT_RADIUS)?;
        if radius > MAX_RADIUS {
            return Err(format!("--radius 最大 {MAX_RADIUS}"));
        }
        let radius = (if world_view { radius.max(2) } else { radius }) as i32;
        Ok(Self {
            compare,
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
        let fancy = tier.lit();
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
mod tests;
