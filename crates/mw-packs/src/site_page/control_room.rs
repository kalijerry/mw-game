//! 控制室面板的页面：停没停车、几条回路在跑、每条回路的工艺和结论，和开停车按钮。

use super::{SiteAction, SitePage, SiteValue};

/// 页面上的一条回路：工艺和结论用语言条目的后缀。
pub struct ControlLoop {
    /// 工艺，例如 `electrolysis`。
    pub process: &'static str,
    /// 结论，例如 `steady`；没整定是 `untuned`。
    pub effect: &'static str,
    /// 机器是不是放行着。
    pub running: bool,
}

/// `loops` 按开车顺序排。
pub fn control_room_page(stopped: bool, loops: &[ControlLoop]) -> SitePage {
    let state = if stopped { "cr_stopped" } else { "cr_running" };
    let running = loops.iter().filter(|l| l.running).count();
    let mut rows = vec![
        ("cr_state".into(), SiteValue::Key(state.into())),
        (
            "cr_count".into(),
            SiteValue::Text(format!("{running} / {}", loops.len())),
        ),
    ];
    rows.extend(loops.iter().map(|l| {
        let on = u8::from(l.running);
        let value = format!("{}.{}.{on}", l.process, l.effect);
        ("cr_loop".into(), SiteValue::Text(value))
    }));
    let key = if stopped {
        "control_room_start"
    } else {
        "control_room_stop"
    };
    let action = SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    };
    SitePage {
        kind: "control_room".into(),
        rows,
        actions: vec![action],
    }
}
