//! 把报警结果写入统一的 `mw-diag/1` 文本报告。

use super::Alert;
use mw_optrace::text::{Header, Limits, Line, Redactor, Report};

/// 把报警摘要和 `== alerts ==` 分节附加到现有报告里。
pub fn append_to_report(alerts: &[Alert], report: &mut Report) {
    for a in alerts {
        report.summary(
            Line::new("finding")
                .field("severity", a.severity.code())
                .field("code", a.code.code())
                .field("value", format!("{:.2}{}", a.value, a.unit))
                .field("threshold", format!("{:.2}{}", a.threshold, a.unit))
                .field("cause", &a.cause)
                .field("basis", "measured")
                .field("see", a.see()),
        );
        report.push(
            "alerts",
            Line::new("alert")
                .field("severity", a.severity.code())
                .field("code", a.code.code())
                .field("value", format!("{:.2}{}", a.value, a.unit))
                .field("threshold", format!("{:.2}{}", a.threshold, a.unit))
                .field("detail", &a.detail)
                .field("cause", &a.cause)
                .field("basis", "measured")
                .field("see", a.see())
                .important(),
        );
    }
}

/// 渲染一份仅包含报警结论的完整 `mw-diag/1` 文本。
pub fn render_report(alerts: &[Alert], header: Header) -> String {
    let mut report = Report::new(header);
    if alerts.is_empty() {
        report.summary(
            Line::new("finding")
                .field("severity", "info")
                .field("code", "alerts_ok")
                .field("basis", "measured"),
        );
    } else {
        append_to_report(alerts, &mut report);
    }
    report.render(&Limits::default(), &Redactor::local(Vec::new()))
}
