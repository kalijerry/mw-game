//! 帧阶段基准的样本与报告：每轮取分位数，再取各轮的中位数和离散度。

use super::{Rig, DEFAULT_WORLD_SEED};
use mw_graphics::{voxel::pack::Tier, DrawTimes, VoxelStats};
use std::time::Duration;

const PHASES: [&str; 12] = [
    "准备合计",
    "剔除",
    "排序",
    "批计划",
    "写缓冲",
    "场景合计",
    "界面布局",
    "界面网格化",
    "界面上传",
    "界面记录",
    "界面合计",
    "全部",
];

/// 一轮里每个阶段的逐帧耗时，微秒。
#[derive(Default)]
pub struct Samples {
    phases: [Vec<f32>; PHASES.len()],
    uploads: Vec<f32>,
    /// 一帧从开始到显卡做完的墙钟时间。
    wall: Vec<f32>,
}

impl Samples {
    pub fn push_wall(&mut self, cost: Duration) {
        self.wall.push(cost.as_secs_f32() * 1_000_000.);
    }

    pub fn push(&mut self, layout: Duration, t: DrawTimes, upload: Option<Duration>) {
        let d = t.detail;
        let layout = layout.as_secs_f32() * 1000.;
        let row = [
            d.prepare(),
            d.cull,
            d.sort,
            d.batch,
            d.write,
            t.scene,
            layout,
            d.hud_mesh,
            d.hud_upload,
            d.hud_record,
            layout + t.hud,
            layout + t.scene + t.hud,
        ];
        // 重传在原有计时段之前发生，单列读数，保留“全部”的历史口径。
        if let Some(cost) = upload {
            self.uploads.push(cost.as_secs_f32() * 1_000_000.);
        }
        for (list, ms) in self.phases.iter_mut().zip(row) {
            list.push(ms * 1000.);
        }
    }
}

/// 升序第 `p` 千分位，口径与 `mw_play::bench` 相同（向上取整）。
fn at(sorted: &[f32], p: usize) -> f32 {
    let i = (sorted.len() * p).div_ceil(1000).saturating_sub(1);
    sorted.get(i).copied().unwrap_or(0.)
}

/// 中位数，以及最大最小之差的一半。
fn spread(mut v: Vec<f32>) -> (f32, f32) {
    v.sort_by(f32::total_cmp);
    let half = v.last().zip(v.first()).map_or(0., |(a, b)| (a - b) / 2.);
    (at(&v, 500), half)
}

impl Rig {
    pub(super) fn report_header(
        &mut self,
        from_save: bool,
        frames: usize,
        rounds: usize,
    ) -> String {
        let (tier, fast_raster) = self.gpu.voxels().map_or((None, None), |(voxels, _)| {
            let tier = match voxels.tier() {
                Tier::Baseline => "baseline",
                Tier::Low => "low",
                Tier::Medium => "medium",
                Tier::High => "high",
                Tier::Top => "top",
                Tier::Cinema => "cinema",
            };
            (Some(tier), Some(voxels.fast_raster()))
        });
        // 仅记录实际来源。存档名、路径和存档里的用户数据均不进报告。
        let world_source = if from_save {
            "save-copy".into()
        } else {
            format!("generated-{DEFAULT_WORLD_SEED}")
        };
        let gpu = self.gpu.gpu_report();
        let metadata = serde_json::json!({
            "version": 1,
            "tier": tier,
            "fast_raster": fast_raster,
            "view_radius_chunks": self.world.game.view_distance(),
            "world_source": world_source,
            "driver": gpu_label(&gpu.driver),
            "driver_info": gpu_label(&gpu.driver_info),
        });
        let [width, height] = self.size;
        let (ratio, eye) = (self.ratio, self.eye);
        let name = gpu_label(&gpu.name).unwrap_or("未知");
        let backend = &gpu.backend;
        format!(
            "# 帧阶段基准\n\n- 显卡：{name}（{backend}），界面 {width}×{height}，像素比 {ratio}，相机 {eye}\n- 每轮 {frames} 帧，共 {rounds} 轮。数字是各轮分位数的中位数，± 是各轮极差的一半，单位微秒。\n- 运行元数据：{metadata}\n"
        )
    }
}

fn gpu_label(text: &str) -> Option<&str> {
    // 路径、地址或会打断报告行的值不写入。设备未提供字段时也记为未知。
    let text = text.trim();
    (!text.is_empty()
        && !text.contains(['/', '\\', '@', '\u{2028}', '\u{2029}'])
        && !text.chars().any(char::is_control))
    .then_some(text)
}

fn phase_row<'a>(phase: &str, values: impl Iterator<Item = &'a Vec<f32>>) -> String {
    let sorted: Vec<_> = values
        .map(|list| {
            let mut v = list.clone();
            v.sort_by(f32::total_cmp);
            v
        })
        .collect();
    let of = |p| spread(sorted.iter().map(|v| at(v, p)).collect());
    let ((p50, e50), (p99, e99), (max, _)) = (of(500), of(990), of(1000));
    format!("| {phase} | {p50:.1} | {e50:.1} | {p99:.1} | {e99:.1} | {max:.1} |\n")
}

pub fn rows(name: &str, stats: Option<VoxelStats>, rounds: &[Samples], edit: bool) -> String {
    let s = stats.unwrap_or_default();
    let mut out = format!(
        "\n## {name}\n\n可见区块 {}，绘制调用 {}，缓冲页 {}\n\n| 阶段 | P50 | ± | P99 | ± | 最大 |\n|---|---:|---:|---:|---:|---:|\n",
        s.visible_chunks, s.draw_calls, s.arena_pages
    );
    for (i, phase) in PHASES.iter().enumerate() {
        out += &phase_row(phase, rounds.iter().map(|r| &r.phases[i]));
    }
    if rounds.iter().all(|r| !r.wall.is_empty()) {
        out += &phase_row("整帧含显卡", rounds.iter().map(|r| &r.wall));
    }
    if edit {
        let measured: usize = rounds.iter().map(|r| r.uploads.len()).sum();
        let frames: usize = rounds.iter().map(|r| r.phases[0].len()).sum();
        if measured > 0 {
            let uploads = rounds.iter().map(|r| &r.uploads).filter(|v| !v.is_empty());
            out += &phase_row("区块重传", uploads);
        }
        out += &format!(
            "\n区块重传样本 {measured} / {frames}，只统计发生重传的帧和轮次，未计入“全部”。\n"
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_round_up_and_spread_is_half_the_range() {
        let v: Vec<f32> = (1..=200).map(|n| n as f32).collect();
        assert_eq!((at(&v, 500), at(&v, 990), at(&v, 1000)), (100., 198., 200.));
        assert_eq!(at(&[], 500), 0.);
        assert_eq!(spread(vec![5., 1., 3.]), (3., 2.));
    }

    #[test]
    fn reuploads_exclude_empty_frames_and_leave_existing_totals_alone() {
        let mut frames = Samples::default();
        let draw = DrawTimes {
            scene: 1.,
            hud: 2.,
            ..DrawTimes::default()
        };
        frames.push(Duration::from_millis(1), draw, None);
        frames.push(
            Duration::from_millis(1),
            draw,
            Some(Duration::from_micros(123)),
        );
        let mut blank = Samples::default();
        blank.push(Duration::from_millis(1), draw, None);
        let report = rows("edit-idle", None, &[blank, frames], true);
        assert!(report.contains("区块重传样本 1 / 3"));
        assert!(report.contains("| 区块重传 | 123.0 | 0.0 | 123.0 | 0.0 | 123.0 |"));
        assert!(report.contains("| 全部 | 4000.0 | 0.0 | 4000.0 | 0.0 | 4000.0 |"));
    }

    #[test]
    fn no_reupload_is_distinct_from_a_zero_duration_sample() {
        let mut frames = Samples::default();
        frames.push(Duration::ZERO, DrawTimes::default(), None);
        let samples = std::slice::from_ref(&frames);
        let report = rows("edit-idle", None, samples, true);
        assert!(report.contains("区块重传样本 0 / 1"));
        assert!(!report.contains("| 区块重传 |"));
        assert!(!rows("still-idle", None, samples, false).contains("区块重传"));
        frames.push(Duration::ZERO, DrawTimes::default(), Some(Duration::ZERO));
        let report = rows("edit-idle", None, &[frames], true);
        assert!(report.contains("区块重传样本 1 / 2"));
        assert!(report.contains("| 区块重传 | 0.0 |"));
    }
}
