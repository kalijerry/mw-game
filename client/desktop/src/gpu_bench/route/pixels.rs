//! 遮挡剔除对比的画面核对：同一机位关、开各截一张，关掉后再截一张当底噪。

use super::{Bench, Trial, WARMUP};
use crate::gpu_bench::args::Plan;
use crate::gpu_bench::case::Case;
use crate::gpu_bench::report::PixelCheck;
use crate::gpu_bench::stations::Station;
use std::path::{Path, PathBuf};

/// 某个颜色通道差超过这么多才算不同。云和全局光照逐帧累积，两次截图总有几级的抖动。
const TOLERANCE: u8 = 16;

pub(super) fn shot(dir: &Path, s: &Station, case: &Case) -> PathBuf {
    let suffix = if case.cull { "-cull" } else { "" };
    dir.join(format!("{}{suffix}.png", s.key))
}

/// 任一配置没测成就不核对。
pub(super) fn check(
    bench: &mut Bench<'_>,
    s: &Station,
    plan: &Plan,
    dir: &Path,
) -> Result<Option<PixelCheck>, String> {
    let [off, on] = [shot(dir, s, &plan.cases[0]), shot(dir, s, &plan.cases[1])];
    if !off.is_file() || !on.is_file() {
        return Ok(None);
    }
    if matches!(bench.measure(s, &plan.cases[0], WARMUP)?, Trial::Skipped(_)) {
        return Ok(None);
    }
    let again = dir.join(format!("{}-again.png", s.key));
    bench.draw(s, 0, Some(&again))?;
    Ok(Some(PixelCheck {
        station: s.key,
        changed: mw_graphics::differing_pixels(&off, &on, TOLERANCE)?,
        noise: mw_graphics::differing_pixels(&off, &again, TOLERANCE)?,
    }))
}
