//! 把子进程写出的报告变成页面上的结果表。

use crate::gpu_bench::summary::{self, Row};
use mw_ui::perf_screen::{PerfRow, PerfView};
use std::path::Path;

fn label(row: &Row) -> String {
    let tier = mw_ui::i18n::tr(&format!("desk.perf.tier.{}", row.tier));
    if row.scale >= 100 {
        return tier;
    }
    let method = if row.own {
        "desk.perf.own"
    } else {
        "desk.perf.general"
    };
    format!("{tier} · {}% {}", row.scale, mw_ui::i18n::tr(method))
}

pub(super) fn view(dir: &Path) -> PerfView {
    let read = std::fs::read_to_string(dir.join("gpu-bench.json")).map_err(|e| e.to_string());
    if let Some(compared) = read.as_ref().ok().and_then(|text| compared(text)) {
        return compared;
    }
    match read.and_then(|text| summary::parse(&text)) {
        Ok(s) => PerfView::Done {
            adapter: s.adapter,
            columns: s.sizes.iter().map(|[w, h]| format!("{w}×{h}")).collect(),
            rows: s
                .rows
                .iter()
                .map(|row| PerfRow {
                    label: label(row),
                    values: (row.fps.iter())
                        .map(|v| v.map_or_else(|| "—".to_owned(), |fps| format!("{fps:.0}")))
                        .collect(),
                })
                .collect(),
        },
        Err(why) => PerfView::Failed(why),
    }
}

/// 遮挡剔除对比的结果：每个机位关、开各多少帧，以及画面是否一致。普通测试返回 `None`。
fn compared(text: &str) -> Option<PerfView> {
    let found = summary::occlusion(text)?;
    let fps = |v: Option<f64>| v.map_or_else(|| "—".to_owned(), |fps| format!("{fps:.0}"));
    let pixels = mw_ui::i18n::tr(match found.same_picture {
        Some(true) => "desk.perf.same_picture",
        Some(false) => "desk.perf.different_picture",
        None => "desk.perf.not_compared",
    });
    Some(PerfView::Done {
        adapter: format!("{} · {pixels}", found.adapter),
        columns: ["desk.perf.occlusion_off", "desk.perf.occlusion_on"]
            .map(mw_ui::i18n::tr)
            .to_vec(),
        rows: found
            .rows
            .iter()
            .map(|(station, values)| PerfRow {
                label: mw_ui::i18n::tr(&format!("desk.perf.station.{station}")),
                values: values.map(fps).to_vec(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu_bench::case::tier_key;
    use mw_graphics::voxel::pack::Tier;

    /// 每一档在结果表里都有叫法，不会把内部名字露给玩家。
    #[test]
    fn every_tier_has_a_name_on_the_page() {
        use Tier::{Baseline, High, Low, Medium, Top};
        for tier in [Baseline, Low, Medium, High, Top].map(tier_key) {
            let row = Row {
                tier: tier.into(),
                scale: 100,
                own: false,
                fps: vec![],
            };
            assert!(!label(&row).contains("desk.perf"), "{tier}");
        }
    }
}
