//! 报警规则（下）：命令排队越积越长、往返时间突增、两端状态不一致。

use super::{Alert, AlertCode, AlertInput, AlertTarget, Severity, Thresholds};
use mw_optrace::{action_name, OpSummary, Outcome, ServerOp};
use std::collections::BTreeMap;

fn median_u64(values: &mut [u64]) -> u64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 0 {
        values[mid - 1] / 2 + values[mid] / 2
    } else {
        values[mid]
    }
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let sq: f64 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
    sq.sqrt()
}

pub(super) fn queue_buildup(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    if let Some(alert) = queue_depth_alert(input, th) {
        return Some(alert);
    }
    let mut waits: Vec<(u64, u64, &OpSummary)> = input
        .ops
        .iter()
        .filter_map(|o| {
            let start = o.press.or(o.queued)?;
            let sent = o.sent?;
            Some((start, sent.saturating_sub(start), o))
        })
        .collect();
    if waits.len() < th.queue_min_ops {
        return None;
    }
    waits.sort_by_key(|(start, _, _)| *start);
    let split = waits.len() / 2;
    let mut head: Vec<u64> = waits[..split].iter().map(|(_, w, _)| *w).collect();
    let mut tail: Vec<u64> = waits[split..].iter().map(|(_, w, _)| *w).collect();
    let head_med = median_u64(&mut head);
    let tail_med = median_u64(&mut tail);
    let growing = tail_med as f64 >= head_med.max(1) as f64 * th.queue_growth_factor;
    if tail_med < th.queue_warn_us || (!growing && tail_med < th.queue_high_us) {
        return None;
    }
    let recent = &waits[split..];
    let (_, _, sample) = recent.iter().max_by_key(|(_, w, _)| *w)?;
    let severity = if tail_med >= th.queue_high_us {
        Severity::High
    } else {
        Severity::Warn
    };
    let (tail_ms, head_ms, th_ms) = (
        tail_med as f64 / 1000.0,
        head_med as f64 / 1000.0,
        th.queue_warn_us as f64 / 1000.0,
    );
    let gap = |from: Option<u64>, to: Option<u64>| to?.checked_sub(from?);
    let describe_ms = |us: Option<u64>| {
        us.map_or_else(
            || "无有效记录".to_owned(),
            |us| format!("{:.1}ms", us as f64 / 1000.0),
        )
    };
    let phase = |mut values: Vec<u64>| {
        let n = values.len();
        let median = describe_ms((n > 0).then(|| median_u64(&mut values)));
        format!("{median}（{n} 条）")
    };
    let press_wait = phase(
        recent
            .iter()
            .filter_map(|(_, _, o)| gap(o.press, o.queued))
            .collect(),
    );
    let queue_wait = phase(
        recent
            .iter()
            .filter_map(|(_, _, o)| gap(o.queued, o.sent))
            .collect(),
    );
    let sample_press = describe_ms(gap(sample.press, sample.queued));
    let sample_queue = describe_ms(gap(sample.queued, sample.sent));
    let action = action_name(sample.action);
    Some(Alert {
        code: AlertCode::QueueBuildup,
        severity,
        value: tail_ms,
        threshold: th_ms,
        unit: "ms",
        detail: format!(
            "发出前总耗时中位数 {head_ms:.1} → {tail_ms:.1}ms（阈值 {th_ms:.0}ms）。\
             近期分段中位数：按键至入队 {press_wait}，入队至发出 {queue_wait}。\
             近期总耗时最长的样本 {action}：按键至入队 {sample_press}，入队至发出 {sample_queue}"
        ),
        cause: "按键后尚未入队的等待也会抬高总耗时，无按键记录时从入队开始计时".to_owned(),
        target: AlertTarget::Op {
            trace: sample.trace,
            ev: input.ev_of(sample.trace),
        },
    })
}

fn queue_depth_alert(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    if input.queue_depths.len() < 4 {
        return None;
    }
    let mut samples = input.queue_depths.clone();
    samples.sort_by_key(|s| s.at_us);
    let split = samples.len() / 2;
    let head_avg = samples[..split].iter().map(|s| s.depth).sum::<u64>() as f64 / split as f64;
    let tail_avg = samples[split..].iter().map(|s| s.depth).sum::<u64>() as f64
        / (samples.len() - split) as f64;
    let growing = tail_avg >= head_avg.max(1.0) * th.queue_growth_factor;
    if tail_avg < th.queue_depth_warn as f64 || (!growing && tail_avg < th.queue_depth_high as f64)
    {
        return None;
    }
    let severity = if tail_avg >= th.queue_depth_high as f64 {
        Severity::High
    } else {
        Severity::Warn
    };
    let target = input
        .ops
        .last()
        .map_or(AlertTarget::Frame { number: 0 }, |o| AlertTarget::Op {
            trace: o.trace,
            ev: input.ev_of(o.trace),
        });
    Some(Alert {
        code: AlertCode::QueueBuildup,
        severity,
        value: tail_avg,
        threshold: th.queue_depth_warn as f64,
        unit: "条",
        detail: format!(
            "队列深度采样均值 {head_avg:.1} → {tail_avg:.1} 条（阈值 {} 条）",
            th.queue_depth_warn
        ),
        cause: "深度采样记录了待处理命令数，可结合分段耗时核对等待位置".to_owned(),
        target,
    })
}

pub(super) fn rtt_spike(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    let mut rtts: Vec<(u64, u64, u64)> = input
        .ops
        .iter()
        .filter(|o| o.retries == 0)
        .filter_map(|o| {
            let sent = o.sent?;
            let reply = o.reply?;
            Some((sent, reply.saturating_sub(sent), o.trace))
        })
        .collect();
    if rtts.len() < th.rtt_min_samples {
        return None;
    }
    rtts.sort_by_key(|(sent, _, _)| *sent);
    let tail_len = (rtts.len() / 5).clamp(2, 5).min(rtts.len() - 1);
    let split = rtts.len() - tail_len;
    let mut base: Vec<u64> = rtts[..split].iter().map(|(_, r, _)| *r).collect();
    let mut tail: Vec<u64> = rtts[split..].iter().map(|(_, r, _)| *r).collect();
    let base_med = median_u64(&mut base).max(th.rtt_baseline_min_us);
    let tail_med = median_u64(&mut tail);
    let needed = ((base_med as f64 * th.rtt_spike_factor) as u64).max(th.rtt_min_spike_us);
    if tail_med < needed {
        return None;
    }
    let worst = rtts[split..].iter().max_by_key(|(_, r, _)| *r)?;
    let severity = if tail_med >= th.rtt_high_us {
        Severity::High
    } else {
        Severity::Warn
    };
    let (tail_ms, base_ms, need_ms) = (
        tail_med as f64 / 1000.0,
        base_med as f64 / 1000.0,
        needed as f64 / 1000.0,
    );
    Some(Alert {
        code: AlertCode::RttSpike,
        severity,
        value: tail_ms,
        threshold: need_ms,
        unit: "ms",
        detail: format!(
            "往返时间从基线 {base_ms:.1}ms 突增至 {tail_ms:.1}ms（阈值 {need_ms:.0}ms）"
        ),
        cause: "网络抖动、临时丢包或服务端单刻耗时突增导致回执延迟".to_owned(),
        target: AlertTarget::Op {
            trace: worst.2,
            ev: input.ev_of(worst.2),
        },
    })
}

pub(super) fn state_mismatch(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    if let Some(report) = &input.states {
        for part in &report.parts {
            if let Some((at_ms, rows)) = part.first() {
                let system = rows
                    .first()
                    .map_or_else(|| "unknown".to_owned(), |r| r.name.clone());
                let count = rows.len();
                let severity = if count >= th.state_critical_systems {
                    Severity::Critical
                } else {
                    Severity::High
                };
                return Some(Alert {
                    code: AlertCode::StateMismatch,
                    severity,
                    value: count as f64,
                    threshold: 1.0,
                    unit: "系统",
                    detail: format!("第 {at_ms}ms 起 {count} 个系统出现分歧（首个 {system}）"),
                    cause: "相同输入下两份状态不一致，可能存在非确定性顺序、时钟依赖或序列化差异"
                        .to_owned(),
                    target: AlertTarget::State { at_ms, system },
                });
            }
        }
    }
    let server_by_op: BTreeMap<u64, &ServerOp> = input
        .server
        .iter()
        .filter(|s| s.op != 0)
        .map(|s| (s.op, s))
        .collect();
    let mut worst_pos: Option<(f64, u64)> = None;
    for o in &input.ops {
        let Some(&s) = server_by_op.get(&o.op) else {
            continue;
        };
        let opposite = matches!(
            (o.outcome, s.outcome),
            (Outcome::Applied, Outcome::NotExecuted) | (Outcome::NotExecuted, Outcome::Applied)
        );
        if opposite {
            return Some(Alert {
                code: AlertCode::StateMismatch,
                severity: Severity::High,
                value: 1.0,
                threshold: 0.0,
                unit: "次",
                detail: format!("操作 #{} 两端结论相反（客户端与服务端不一致）", o.op),
                cause: "客户端预测或回执应用与服务端权威判定不一致，建议检查回滚与状态同步"
                    .to_owned(),
                target: AlertTarget::Op {
                    trace: o.trace,
                    ev: input.ev_of(o.trace),
                },
            });
        }
        // 不比自身位置：客户端记的是按键那一帧，服务端记的是最近一次上报到的位置，不是同一时刻，
        // 飞行时必然差出一两格。走路真的对不上由服务端拉回（移动被拒）来报。
        if let (Some(a), Some(b)) = (o.target, s.target) {
            let d = dist3(a, b);
            if d >= th.pos_mismatch_blocks && worst_pos.is_none_or(|(best, _)| d > best) {
                worst_pos = Some((d, o.trace));
            }
        }
    }
    let (d, trace) = worst_pos?;
    let severity = if d >= th.pos_mismatch_high_blocks {
        Severity::High
    } else {
        Severity::Warn
    };
    Some(Alert {
        code: AlertCode::StateMismatch,
        severity,
        value: d,
        threshold: th.pos_mismatch_blocks,
        unit: "格",
        detail: format!(
            "两端目标位置偏差 {d:.2} 格（阈值 {:.2} 格）",
            th.pos_mismatch_blocks
        ),
        cause: "客户端与服务端对同一时刻的位置认知偏移过大，可能延迟补偿异常或同步丢包".to_owned(),
        target: AlertTarget::Op {
            trace,
            ev: input.ev_of(trace),
        },
    })
}
