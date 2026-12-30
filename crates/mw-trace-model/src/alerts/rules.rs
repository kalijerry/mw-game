//! 报警规则（上）：拒绝率高、拉回频繁、区块超时不出、掉帧。

use super::{Alert, AlertCode, AlertInput, AlertTarget, Severity, Thresholds};
use mw_optrace::chunks::ChunkStage;
use mw_optrace::{Action, OpSummary, Outcome, RULES};
use std::collections::BTreeMap;

fn reject_rule_name(rule: u16) -> &'static str {
    RULES.get(usize::from(rule)).copied().unwrap_or("unknown")
}

fn reject_cause(rule: &str) -> &'static str {
    match rule {
        "out_of_reach" => "两端距离判定偏差，或目标移动叠加上网络延迟导致超出判定距离",
        "cooldown" => "操作触发快于服务端冷却，或本地预测冷却与服务端不同步",
        "stale" => "客户端看到的世界状态已过期，可能存在丢包或高延迟",
        "no_sight" => "服务端判定视线被遮挡，建议对照两端位置记录",
        "no_access" | "locked" => "缺少操作权限或目标已上锁",
        "target_gone" | "missing" => "目标在请求抵达前已消失或被移除",
        "no_space" | "no_room" | "occupied" | "target_occupied" => "目标格位或容器空间不足",
        "wrong_tool" => "手持工具不符合该操作要求",
        _ => "服务端规则拒绝比例过高，建议查看拒绝规则与对应两端位置",
    }
}

fn chunk_cause(stage: ChunkStage, reason: &str) -> &'static str {
    match stage {
        ChunkStage::Requested => "请求已发出但迟迟未回，可能丢包、限流或服务端队列拥堵",
        ChunkStage::ServerQueued => "服务端区块队列积压，加载线程处理速度不足",
        ChunkStage::Generating => "地形生成或读档耗时过长，可能磁盘较慢或生成计算卡顿",
        ChunkStage::Sending => "服务端编码或发送阶段停滞，可能带宽受限或写出阻塞",
        ChunkStage::Received
        | ChunkStage::WaitLight
        | ChunkStage::WaitMesh
        | ChunkStage::WaitUpload => "客户端已收到区块但卡在入世界、光照、网格或上传渲染器",
        ChunkStage::Failed => {
            let low = reason.to_ascii_lowercase();
            if low.contains("rejected") {
                "服务端拒绝了该区块请求（通常超出授权视距或维度状态已变更）"
            } else if low.contains("busy") || low.contains("timeout") {
                "服务端加载队列繁忙或等待超时，区块暂未就绪"
            } else {
                "区块读取或解码失败，请核对失败原因与区域文件"
            }
        }
        _ => "区块流水线长时间未推进，请查看对应区块各阶段耗时",
    }
}

pub(super) fn high_reject_rate(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    let concluded: Vec<&OpSummary> = input
        .ops
        .iter()
        .filter(|o| matches!(o.outcome, Outcome::Applied | Outcome::NotExecuted))
        .collect();
    if concluded.len() < th.reject_min_ops {
        return None;
    }
    let refused: Vec<&OpSummary> = concluded
        .iter()
        .copied()
        .filter(|o| o.outcome == Outcome::NotExecuted)
        .collect();
    let ratio = refused.len() as f64 / concluded.len() as f64;
    if ratio < th.reject_warn_ratio {
        return None;
    }
    let mut by_rule: BTreeMap<&'static str, (usize, u64)> = BTreeMap::new();
    for o in &refused {
        let server_reject = input
            .server
            .iter()
            .find(|s| o.op != 0 && s.op == o.op)
            .and_then(|s| s.reject);
        let rule = o
            .reject
            .or(server_reject)
            .map_or("unknown", |r| reject_rule_name(r.rule));
        let entry = by_rule.entry(rule).or_insert((0, o.trace));
        entry.0 += 1;
        entry.1 = o.trace;
    }
    let (dom_rule, (_, sample_trace)) = by_rule
        .into_iter()
        .max_by_key(|(_, (count, _))| *count)
        .unwrap_or(("unknown", (0, refused[0].trace)));
    let severity = if ratio >= th.reject_high_ratio {
        Severity::High
    } else {
        Severity::Warn
    };
    Some(Alert {
        code: AlertCode::HighRejectRate,
        severity,
        value: ratio * 100.0,
        threshold: th.reject_warn_ratio * 100.0,
        unit: "%",
        detail: format!(
            "拒绝率 {:.1}%（{}/{}，主因 {dom_rule}，阈值 {:.0}%）",
            ratio * 100.0,
            refused.len(),
            concluded.len(),
            th.reject_warn_ratio * 100.0
        ),
        cause: reject_cause(dom_rule).to_owned(),
        target: AlertTarget::Op {
            trace: sample_trace,
            ev: input.ev_of(sample_trace),
        },
    })
}

pub(super) fn frequent_rollback(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    let mut events: Vec<(u64, &OpSummary)> = input
        .ops
        .iter()
        .filter(|o| o.rollback.is_some() || o.action == Action::Move)
        .filter_map(|o| {
            let at = o.rollback.or(o.reply).or(o.sent).or(o.queued).or(o.press)?;
            Some((at, o))
        })
        .collect();
    if events.len() < th.rollback_warn_count {
        return None;
    }
    events.sort_by_key(|(at, _)| *at);
    let mut left = 0usize;
    let mut best = (0usize, 0usize);
    for (right, &(at, _)) in events.iter().enumerate() {
        while at.saturating_sub(events[left].0) > th.rollback_window_us {
            left += 1;
        }
        let count = right - left + 1;
        if count >= best.0 {
            best = (count, right);
        }
    }
    if best.0 < th.rollback_warn_count {
        return None;
    }
    let sample = events.get(best.1)?.1;
    let evidence = rollback_evidence(sample);
    let window_s = th.rollback_window_us as f64 / 1_000_000.0;
    let severity = if best.0 >= th.rollback_high_count {
        Severity::High
    } else {
        Severity::Warn
    };
    Some(Alert {
        code: AlertCode::FrequentRollback,
        severity,
        value: best.0 as f64,
        threshold: th.rollback_warn_count as f64,
        unit: "次",
        detail: format!(
            "{window_s:.0} 秒内回退 {} 次（阈值 {} 次）。样本 {evidence}",
            best.0, th.rollback_warn_count
        ),
        cause: "可结合样本规则和两端位置核对回退原因".to_owned(),
        target: AlertTarget::Op {
            trace: sample.trace,
            ev: input.ev_of(sample.trace),
        },
    })
}

fn rollback_evidence(op: &OpSummary) -> String {
    if op.action == Action::Move {
        if let (Some(_), Some(reject)) = (op.reply, op.reject) {
            let rule = reject_rule_name(reject.rule);
            return format!(
                "移动拉回 {rule}，实际 {:.0} mm / 上限 {:.0} mm",
                reject.actual, reject.limit
            );
        }
        return "移动拉回，缺少服务端规则或数值".to_owned();
    }
    match op.reject {
        Some(reject) => format!("本机撤销预测，拒绝规则 {}", reject_rule_name(reject.rule)),
        None => "本机撤销预测，缺少拒绝规则".to_owned(),
    }
}

pub(super) fn chunk_timeout(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    let cap = input.chunks.as_ref()?;
    let mut bad = Vec::new();
    for c in &cap.chunks {
        let failed = c.stage == ChunkStage::Failed;
        let timed_out = c.stage.is_waiting() && c.stuck_us >= th.chunk_timeout_us;
        if failed || timed_out {
            bad.push(c);
        }
    }
    if bad.is_empty() {
        return None;
    }
    let any_failed = bad.iter().any(|c| c.stage == ChunkStage::Failed);
    let worst = bad
        .iter()
        .max_by_key(|c| (c.stage == ChunkStage::Failed, c.stuck_us))
        .copied()?;
    let severity = if any_failed || bad.len() >= th.chunk_timeout_high_count {
        Severity::High
    } else {
        Severity::Warn
    };
    let stuck_ms = worst.stuck_us as f64 / 1000.0;
    let th_ms = th.chunk_timeout_us as f64 / 1000.0;
    let cause = if !worst.reason.is_empty() {
        format!(
            "{}（{}）",
            chunk_cause(worst.stage, &worst.reason),
            worst.reason
        )
    } else {
        chunk_cause(worst.stage, "").to_owned()
    };
    Some(Alert {
        code: AlertCode::ChunkTimeout,
        severity,
        value: stuck_ms,
        threshold: th_ms,
        unit: "ms",
        detail: format!(
            "{} 个区块超时/失败，最长停留 {stuck_ms:.1}ms（{}，阈值 {th_ms:.0}ms）",
            bad.len(),
            worst.stage.label()
        ),
        cause,
        target: AlertTarget::Chunk { pos: worst.pos },
    })
}

pub(super) fn frame_drop(input: &AlertInput, th: &Thresholds) -> Option<Alert> {
    if input.frames.len() < th.frame_min_samples {
        return None;
    }
    let mut sorted: Vec<f64> = input.frames.iter().map(|f| f.busy_ms).collect();
    sorted.sort_by(f64::total_cmp);
    let idx = ((sorted.len() * 99) / 100).min(sorted.len() - 1);
    let p99 = sorted[idx];
    if p99 <= th.frame_warn_p99_ms {
        return None;
    }
    let worst = input
        .frames
        .iter()
        .max_by(|a, b| a.busy_ms.total_cmp(&b.busy_ms))?;
    let severity = if p99 >= th.frame_critical_p99_ms {
        Severity::Critical
    } else if p99 >= th.frame_high_p99_ms {
        Severity::High
    } else {
        Severity::Warn
    };
    Some(Alert {
        code: AlertCode::FrameDrop,
        severity,
        value: p99,
        threshold: th.frame_warn_p99_ms,
        unit: "ms",
        detail: format!(
            "帧耗时 p99 {p99:.1}ms（最慢帧 {:.1}ms，阈值 {:.1}ms）",
            worst.busy_ms, th.frame_warn_p99_ms
        ),
        cause: "主线程模拟、网格构建或渲染耗时过长，可在时间线中查看最慢帧的分段归因".to_owned(),
        target: AlertTarget::Frame {
            number: worst.number,
        },
    })
}
