//! 开发者探针启用时运行自动报警规则，向 `mw-diag/1` 和游戏内一行提示提供数据。

use super::get;
use mw_net::optrace::{text::Report, Capture};
use mw_telemetry::{Frame, Telemetry};
use mw_trace_model::alerts::{
    append_to_report, evaluate, Alert, AlertCode, AlertInput, FrameSample, Severity, Thresholds,
};
use mw_ui::i18n::{tr, tr_args};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const FRAMES: usize = 600;
const REFRESH_EVERY: Duration = Duration::from_millis(250);

static CACHE: Mutex<Option<(Instant, Vec<Alert>)>> = Mutex::new(None);

/// 窗口失焦会降到每秒 30 帧，那段等待不算掉帧。
fn samples(frames: &[Frame]) -> Vec<FrameSample> {
    let sample = |(i, f): (usize, &Frame)| FrameSample {
        number: i as u64,
        busy_ms: f.busy_us() as f64 / 1000.0,
    };
    frames.iter().enumerate().map(sample).collect()
}

fn collect(hub: &Telemetry) -> Vec<Alert> {
    let mut input = AlertInput::default().with_frames(samples(&hub.recent_frames(FRAMES)));
    if let Some(log) = super::text::ops_log() {
        let cap = Capture {
            start_unix_ms: log.start_unix_ms(),
            events: log.events(),
            server: log.server_records(),
        };
        if !cap.events.is_empty() {
            input = input.with_op_capture(&cap);
        }
    }
    if let Some(diag) = super::text::chunk_diag() {
        let cap = diag.problem_snapshot(Thresholds::default().chunk_timeout_us);
        if !cap.chunks.is_empty() {
            input = input.with_chunks(cap);
        }
    }
    evaluate(&input, &Thresholds::default())
}

fn title_key(code: AlertCode) -> &'static str {
    match code {
        AlertCode::HighRejectRate => "desk.alert.high_reject_rate",
        AlertCode::FrequentRollback => "desk.alert.frequent_rollback",
        AlertCode::ChunkTimeout => "desk.alert.chunk_timeout",
        AlertCode::FrameDrop => "desk.alert.frame_drop",
        AlertCode::QueueBuildup => "desk.alert.queue_buildup",
        AlertCode::RttSpike => "desk.alert.rtt_spike",
        AlertCode::StateMismatch => "desk.alert.state_mismatch",
    }
}

/// 供 `mw-diag/1` 文本调用，把当前报警写入摘要和 `== alerts ==` 分节。
pub(super) fn append_diag(hub: &Telemetry, report: &mut Report) {
    let alerts = collect(hub);
    if !alerts.is_empty() {
        append_to_report(&alerts, report);
    }
}

/// 供 HUD 每帧读取的一行报警提示与级别（1 预警 / 2 严重 / 3 危急）。
/// 开发者工具未开启或无异常时返回 `None`，每 250ms 最多重算一次。
pub fn alert_line() -> Option<(String, u8)> {
    let d = get()?;
    let mut cache = CACHE.lock().ok()?;
    let alerts = match cache.as_ref() {
        Some((at, saved)) if at.elapsed() < REFRESH_EVERY => saved.clone(),
        _ => {
            let fresh = collect(&d.hub);
            *cache = Some((Instant::now(), fresh.clone()));
            fresh
        }
    };
    let top = alerts.first()?;
    let title = tr(title_key(top.code));
    let text = if alerts.len() == 1 {
        tr_args(
            "desk.alert.line",
            &[("title", &title), ("detail", &top.detail)],
        )
    } else {
        let more = (alerts.len() - 1).to_string();
        tr_args(
            "desk.alert.line_more",
            &[("title", &title), ("detail", &top.detail), ("n", &more)],
        )
    };
    let level = match top.severity {
        Severity::Warn => 1,
        Severity::High => 2,
        Severity::Critical => 3,
    };
    Some((text, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_in_the_background_is_not_a_frame_drop() {
        // 真机上切出去再切回来的样子：多数帧 7 毫秒，切出去那几帧每帧约 35 毫秒。
        let alarm = |idle_us| {
            let frames: Vec<Frame> = (0..FRAMES)
                .map(|i| match i {
                    0..8 => Frame {
                        dt_us: 35_700,
                        idle_us,
                        ..Default::default()
                    },
                    _ => Frame {
                        dt_us: 7_300,
                        ..Default::default()
                    },
                })
                .collect();
            let input = AlertInput::default().with_frames(samples(&frames));
            evaluate(&input, &Thresholds::default())
        };
        assert!(alarm(35_700).is_empty(), "主动等的时间不算");
        assert_eq!(alarm(0)[0].code, AlertCode::FrameDrop, "真的慢照样报");
    }
}
