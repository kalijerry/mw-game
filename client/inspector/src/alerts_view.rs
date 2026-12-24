//! 调试器自动报警页面：汇总触发数值、可能原因、集中阈值表与一键跳转。

use crate::alerts::severity_color;
use crate::state::State;
use crate::theme;
use egui::{ComboBox, Frame, RichText, ScrollArea, Stroke, Ui};
use mw_trace_model::alerts::{AlertCode, AlertTarget, Severity, Thresholds};

fn toolbar(ui: &mut Ui, state: &mut State) {
    let mut refresh = false;
    let mut close = false;
    let Some(alerts) = &mut state.alerts else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong("自动报警");
        ui.weak(&alerts.source_label);
        ui.separator();
        let sev_label = alerts.filter_severity.map_or("全部级别", Severity::label);
        ComboBox::from_id_salt("alert_sev_filter")
            .selected_text(sev_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut alerts.filter_severity, None, "全部级别");
                for sev in [Severity::Critical, Severity::High, Severity::Warn] {
                    ui.selectable_value(&mut alerts.filter_severity, Some(sev), sev.label());
                }
            });
        let code_label = alerts.filter_code.map_or("全部规则", AlertCode::label);
        ComboBox::from_id_salt("alert_code_filter")
            .selected_text(code_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut alerts.filter_code, None, "全部规则");
                for code in AlertCode::ALL {
                    ui.selectable_value(&mut alerts.filter_code, Some(code), code.label());
                }
            });
        if ui.button("重算当前录制").clicked() {
            refresh = true;
        }
        if ui.button("复制文本给 AI").clicked() {
            alerts.copy();
        }
        if ui.button("返回").clicked() {
            close = true;
        }
        match &alerts.clip.copied {
            Some(Ok(())) => ui.weak("已复制"),
            Some(Err(e)) => ui.weak(format!("复制失败：{e}")),
            None => ui.weak(""),
        };
    });
    if refresh {
        state.open_alerts();
    } else if close {
        state.alerts = None;
    }
}

fn summary_counts(ui: &mut Ui, state: &State) {
    let Some(alerts) = &state.alerts else {
        return;
    };
    let (mut crit, mut high, mut warn) = (0usize, 0usize, 0usize);
    for a in &alerts.items {
        match a.severity {
            Severity::Critical => crit += 1,
            Severity::High => high += 1,
            Severity::Warn => warn += 1,
        }
    }
    ui.horizontal_wrapped(|ui| {
        if alerts.items.is_empty() {
            ui.colored_label(theme::LOGISTICS, "当前未触发任何异常报警");
        } else {
            ui.colored_label(theme::DANGER, format!("危急 {crit}"));
            ui.colored_label(theme::ACCENT, format!("严重 {high}"));
            ui.colored_label(theme::POWER, format!("预警 {warn}"));
        }
        ui.separator();
        let th = Thresholds::default();
        ui.weak(format!(
            "阈值：拒绝≥{:.0}% · 拉回≥{}/{:.0}s · 区块≥{:.1}s · 帧p99>{:.1}ms · 排队≥{:.0}ms · RTT≥{:.1}x/{:.0}ms · 偏移≥{:.1}格",
            th.reject_warn_ratio * 100.0,
            th.rollback_warn_count,
            th.rollback_window_us as f64 / 1_000_000.0,
            th.chunk_timeout_us as f64 / 1_000_000.0,
            th.frame_warn_p99_ms,
            th.queue_warn_us as f64 / 1000.0,
            th.rtt_spike_factor,
            th.rtt_min_spike_us as f64 / 1000.0,
            th.pos_mismatch_blocks,
        ));
    });
}

fn jump_label(target: &AlertTarget) -> String {
    match target {
        AlertTarget::Op { ev, trace } if *ev != 0 => format!("跳到操作 ev:{ev} (#{trace})"),
        AlertTarget::Op { trace, .. } => format!("跳到操作 #{trace}"),
        AlertTarget::Chunk { pos } => format!("跳到区块 ({}, {}, {})", pos[0], pos[1], pos[2]),
        AlertTarget::Frame { number } => format!("跳到帧 #{number}"),
        AlertTarget::State { at_ms, system } => format!("跳到状态 {at_ms}ms · {system}"),
    }
}

pub fn show(ui: &mut Ui, state: &mut State) {
    toolbar(ui, state);
    ui.separator();
    summary_counts(ui, state);
    ui.add_space(6.0);
    let mut jump: Option<AlertTarget> = None;
    let items: Vec<_> = state
        .alerts
        .as_ref()
        .map(|a| a.visible().cloned().collect())
        .unwrap_or_default();
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        if items.is_empty() {
            ui.weak("没有符合筛选条件的报警。可以打开录制文件或点击左侧“抓自动报警”。");
            return;
        }
        for alert in &items {
            let color = severity_color(alert.severity);
            Frame::new()
                .fill(theme::SURFACE_CONSOLE)
                .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
                .corner_radius(4.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("[{}]", alert.severity.label()))
                                .color(color)
                                .strong(),
                        );
                        ui.strong(alert.code.label());
                        ui.weak(format!(
                            "实测 {:.2}{} / 阈值 {:.2}{}",
                            alert.value, alert.unit, alert.threshold, alert.unit
                        ));
                    });
                    ui.label(&alert.detail);
                    ui.label(
                        RichText::new(format!("可能原因：{}", alert.cause))
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.horizontal(|ui| {
                        ui.weak(format!("see={}", alert.see()));
                        if ui.button(jump_label(&alert.target)).clicked() {
                            jump = Some(alert.target.clone());
                        }
                    });
                });
            ui.add_space(6.0);
        }
    });
    if let Some(target) = jump {
        state.attempt(|s| s.jump_to_alert(&target));
    }
}
