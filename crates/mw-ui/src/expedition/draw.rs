//! 废城探险任务追踪卡、缺件标记与返回报告绘制逻辑。

use super::{
    ExpeditionHudView, ExpeditionOrderView, ExpeditionReturnReportView, ExpeditionStopReason,
};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::mainline::format_clear_time;
use crate::measure::{FallbackMeasure, TextMeasure};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};

const CARD_PAD_X: f32 = 8.0;
const CARD_PAD_Y: f32 = 6.0;

fn order_line(order: &ExpeditionOrderView, default_key: &'static str) -> String {
    let key = if order.title_key.is_empty() {
        default_key
    } else {
        order.title_key
    };
    let name = crate::i18n::tr(key);
    if order.complete {
        format!("{name} · {}", crate::i18n::tr("ui.expedition.order_done"))
    } else {
        let missing: Vec<String> = order
            .rows
            .iter()
            .filter(|r| r.gap() > 0)
            .map(|r| {
                crate::i18n::tr_args(
                    "ui.expedition.missing_row",
                    &[
                        ("item", &r.item),
                        ("gap", &r.gap().to_string()),
                        ("have", &r.delivered.to_string()),
                        ("total", &r.total.to_string()),
                    ],
                )
            })
            .collect();
        if missing.is_empty() {
            name
        } else {
            format!("{name}: {}", missing.join(" · "))
        }
    }
}

fn draw_panel_lines(
    out: &mut DrawList,
    origin: (f32, f32),
    max_w: f32,
    header: String,
    lines: Vec<String>,
    accent_ok: bool,
    accent_warn: bool,
) -> Option<Rect> {
    if max_w < 110.0 {
        return None;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let measure = FallbackMeasure;
    let inner_w = (max_w - CARD_PAD_X * 2.0 - 4.0).max(80.0);
    let cap_h = measure.line_height(FontStyle::Semibold, FONT_CAPTION);
    let body_h = measure.line_height(FontStyle::Regular, FONT_BODY);

    let mut widest = measure.width(&header, FontStyle::Semibold, FONT_CAPTION);
    for line in &lines {
        widest = widest.max(measure.width(line, FontStyle::Regular, FONT_BODY));
    }
    let card_w = (widest + CARD_PAD_X * 2.0 + 4.0).clamp(156.0, max_w);
    let card_h = CARD_PAD_Y * 2.0
        + cap_h
        + if lines.is_empty() { 0.0 } else { 3.0 }
        + body_h * lines.len() as f32;
    let rect = Rect::new(origin.0, origin.1, card_w, card_h);

    let accent = if accent_ok {
        tokens.func_logistics.fg
    } else if accent_warn {
        tokens.func_danger.fg
    } else {
        tokens.accent_primary.fg
    };

    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_hud);
        if !classic {
            out.highlight_edge(rect, r, tokens.border_highlight);
        }
        out.frame_rounded(rect, r, tokens.border_default, 1.0);
    });
    out.fill(Rect::new(rect.x, rect.y, 2.5, rect.h), accent);

    let tx = rect.x + CARD_PAD_X + 2.0;
    let mut ty = rect.y + CARD_PAD_Y;
    out.styled_text(
        tx,
        ty,
        header,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some(inner_w),
        accent,
        Align::Left,
    );
    ty += cap_h + 3.0;
    for line in lines {
        out.styled_text(
            tx,
            ty,
            line,
            FONT_BODY,
            FontStyle::Regular,
            Some(inner_w),
            tokens.text_primary,
            Align::Left,
        );
        ty += body_h;
    }
    Some(rect)
}

/// 绘制可收起的废城探险任务追踪卡（含缺件标记、配电支路、水位进度与持续服务状态）。
pub fn draw_tracker_card(
    out: &mut DrawList,
    origin: (f32, f32),
    max_w: f32,
    view: &ExpeditionHudView,
) -> Option<Rect> {
    let base_header = crate::i18n::tr("ui.expedition.header");
    let header = if view.collapsed {
        format!(
            "{base_header} {}",
            crate::i18n::tr("ui.expedition.collapsed_hint")
        )
    } else {
        base_header
    };
    let warn = !matches!(view.current_stop, ExpeditionStopReason::None);
    if view.collapsed {
        return draw_panel_lines(
            out,
            origin,
            max_w,
            header,
            Vec::new(),
            view.victory_achieved,
            warn,
        );
    }

    let mut lines = vec![
        order_line(&view.lighting, "ui.expedition.order.lighting"),
        order_line(&view.drainage, "ui.expedition.order.drainage"),
        order_line(&view.lift, "ui.expedition.order.lift"),
    ];

    let power_key = if view.grid_powered {
        "ui.expedition.power.on"
    } else {
        "ui.expedition.power.off"
    };
    lines.push(format!(
        "{} · {}",
        crate::i18n::tr(power_key),
        crate::i18n::tr(view.priority.label_key())
    ));
    if view.pump_shortfall_w > 0 || view.lift_shortfall_w > 0 {
        lines.push(crate::i18n::tr_args(
            "ui.expedition.power.shortfall",
            &[
                ("pump", &view.pump_shortfall_w.to_string()),
                ("lift", &view.lift_shortfall_w.to_string()),
            ],
        ));
    }

    lines.push(crate::i18n::tr_args(
        "ui.expedition.water_progress",
        &[
            ("water", &(view.water_ml / 1000).to_string()),
            ("dry", &(view.dry_ml / 1000).to_string()),
        ],
    ));
    lines.push(crate::i18n::tr_args(
        "ui.expedition.stock_line",
        &[
            ("usable", &view.usable_filters.to_string()),
            ("transit", &view.in_transit_filters.to_string()),
            ("gap", &view.filter_gap.to_string()),
        ],
    ));
    if view.required_service_cycles > 0 {
        lines.push(crate::i18n::tr_args(
            "ui.expedition.service_cycles",
            &[
                ("cur", &view.stable_service_cycles.to_string()),
                ("req", &view.required_service_cycles.to_string()),
            ],
        ));
    }
    if warn {
        lines.push(crate::i18n::tr(view.current_stop.label_key()));
    }
    if view.victory_achieved {
        lines.push(crate::i18n::tr("ui.expedition.cleared_badge"));
    }

    draw_panel_lines(
        out,
        origin,
        max_w,
        header,
        lines,
        view.victory_achieved,
        warn,
    )
}

/// 绘制只读返回报告卡片（最长停工原因、持续时间与批次变化汇总）。
pub fn draw_return_report(
    out: &mut DrawList,
    origin: (f32, f32),
    max_w: f32,
    report: &ExpeditionReturnReportView,
) -> Option<Rect> {
    let header = crate::i18n::tr("ui.expedition.report.title");
    let stop_label = crate::i18n::tr(report.longest_stop.label_key());
    let dur = format_clear_time(report.longest_stop_ms);
    let lines = vec![
        crate::i18n::tr_args(
            "ui.expedition.report.longest",
            &[("reason", &stop_label), ("dur", &dur)],
        ),
        crate::i18n::tr_args(
            "ui.expedition.report.batches",
            &[
                ("delivered", &report.delivered_total.to_string()),
                ("transit", &report.in_transit.to_string()),
                ("shortfall", &report.shortfall.to_string()),
            ],
        ),
    ];
    let warn = !matches!(report.longest_stop, ExpeditionStopReason::None);
    draw_panel_lines(out, origin, max_w, header, lines, false, warn)
}
