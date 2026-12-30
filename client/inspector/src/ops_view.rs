//! 联机页面：左上是操作列表和筛选，下面是选中那次的分段时间线和两端位置。

use crate::ops::Ops;
use crate::theme;
use egui::{pos2, vec2, Color32, ComboBox, Grid, Rect, RichText, ScrollArea, Sense, Ui};
use mw_optrace::{action_name, Action, Outcome};
use mw_trace_model::ops::Row;

/// 与 [`mw_optrace::STEPS`] 一一对应。
const NAMES: [&str; 7] = [
    "本机排队",
    "上行（估算）",
    "服务端排队",
    "服务端判定",
    "下行（估算）",
    "交主线程",
    "画面生效",
];
const COLORS: [Color32; 7] = [
    theme::TEXT_DISABLED,
    theme::FLUID,
    theme::POWER,
    theme::LOGISTICS,
    theme::PROCESS,
    theme::ACCENT_DIM,
    theme::ACCENT,
];
/// 列表一次最多列这么多行，新的在前。
const ROWS: usize = 200;

fn word(action: Option<Action>) -> &'static str {
    action.map_or("全部种类", action_name)
}

fn filters(ui: &mut Ui, ops: &mut Ops) {
    ui.horizontal(|ui| {
        ComboBox::from_id_salt("kind")
            .selected_text(word(ops.filter.action))
            .show_ui(ui, |ui| {
                use Action::*;
                let all = [Attack, Shoot, Break, Place, Use, Inventory, Move, Other];
                for v in std::iter::once(None).chain(all.map(Some)) {
                    ui.selectable_value(&mut ops.filter.action, v, word(v));
                }
            });
        ui.checkbox(&mut ops.filter.failed, "只看失败");
        ui.label("总耗时至少");
        ui.add(egui::DragValue::new(&mut ops.filter.min_ms).suffix(" 毫秒"));
        if ui.button("复制文本给 AI").clicked() {
            ops.copy();
        }
        match &ops.clip.copied {
            Some(Ok(())) => ui.weak("已复制"),
            Some(Err(e)) => ui.weak(format!("复制不了（{e}），改用 --text")),
            None => ui.weak(""),
        };
    });
}

fn list(ui: &mut Ui, ops: &mut Ops) {
    let filter = ops.filter;
    let visible = ops
        .rows
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, row)| filter.keeps(row))
        .take(ROWS);
    if !visible.clone().any(|(i, _)| ops.picked == Some(i)) {
        ops.picked = visible.clone().next().map(|(i, _)| i);
    }
    if ops.picked.is_none() {
        ui.weak("没有符合筛选条件的操作。");
        return;
    }

    Grid::new("ops").striped(true).show(ui, |ui| {
        for head in ["#", "种类", "总耗时", "结论"] {
            ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
        }
        ui.end_row();
        for (i, row) in visible {
            let picked = ops.picked == Some(i);
            if ui
                .selectable_label(picked, row.client.trace.to_string())
                .clicked()
            {
                ops.picked = Some(i);
            }
            ui.label(action_name(row.client.action));
            let total = row.measured_total_us().map_or_else(
                || "没有数据".to_owned(),
                |us| format!("{:.1} 毫秒", us as f64 / 1000.),
            );
            ui.label(total);
            let verdict = RichText::new(row.verdict());
            ui.label(if row.failed() {
                verdict.color(theme::DANGER)
            } else {
                verdict
            });
            ui.end_row();
        }
    });
}

/// 分段条：长度按耗时比例，下面列出每段的数。
fn timeline(ui: &mut Ui, row: &Row) {
    let known: u64 = row.steps.iter().flatten().sum();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2., theme::SURFACE_RECESSED);
    let mut x = rect.left();
    for (us, color) in row.steps.iter().zip(COLORS) {
        let Some(us) = us else { continue };
        let width = (*us as f64 / known.max(1) as f64) as f32 * rect.width();
        let part = Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height()));
        painter.rect_filled(part, 0., color);
        x += width;
    }
    ui.horizontal_wrapped(|ui| {
        for ((name, us), color) in NAMES.iter().zip(row.steps).zip(COLORS) {
            let value = us.map_or("没有数据".to_owned(), |us| {
                format!("{:.1} 毫秒", us as f64 / 1000.)
            });
            ui.label(RichText::new("■").color(color));
            ui.label(format!("{name} {value}"));
            ui.add_space(8.);
        }
    });
}

fn place(p: Option<[f64; 3]>) -> String {
    p.map_or("没有".to_owned(), |p| {
        format!("({:.2}, {:.2}, {:.2})", p[0], p[1], p[2])
    })
}

fn distance(a: Option<[f64; 3]>, b: Option<[f64; 3]>) -> String {
    a.zip(b).map_or("没有".to_owned(), |(a, b)| {
        let square: f64 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
        format!("{:.2} 格", square.sqrt())
    })
}

fn server_note(row: &Row, has_server_records: bool) -> Option<&'static str> {
    let c = &row.client;
    match row.server {
        Some(s) if s.started_us == 0 => Some("服务端已收到，记录里没有判定开始时刻。"),
        Some(s) if s.ended_us == 0 => Some("服务端已开始判定，记录里没有判定结束时刻。"),
        Some(_) => None,
        None if matches!(c.outcome, Outcome::NotSent | Outcome::Superseded) => {
            Some("这次操作未发出，因此没有服务端记录。")
        }
        None if c.action == Action::Move => Some("移动回拉没有单独的服务端操作记录。"),
        None if c.op == 0 => Some("本次记录缺少线上操作号，无法关联服务端记录。"),
        None if c.reply.is_none() => Some("本次记录缺少客户端回执，无法确认是否已查询服务端。"),
        None if has_server_records => Some("这份录制有服务端数据，但缺少本次操作对应的记录。"),
        None => Some(
            "这份录制没有服务端记录。可能尚未取回、取回失败、服主未授权（--op-trace shared），\
             或服务端版本不支持操作追踪。录制未保存具体原因。",
        ),
    }
}

fn positions(ui: &mut Ui, row: &Row) {
    let c = &row.client;
    let s = row.server;
    if c.action == Action::Move {
        ui.label(format!("客户端记录的回拉落点：{}", place(c.own)));
        return;
    }
    let (own, target) = (s.and_then(|s| s.own), s.and_then(|s| s.target));
    Grid::new("positions").striped(true).show(ui, |ui| {
        for head in ["", "客户端按键时", "服务端判定时"] {
            ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
        }
        ui.end_row();
        for (name, a, b) in [
            ("自己脚底", place(c.own), place(own)),
            ("目标", place(c.target), place(target)),
            ("两者距离", distance(c.own, c.target), distance(own, target)),
        ] {
            ui.label(name);
            ui.label(a);
            ui.label(b);
            ui.end_row();
        }
    });
    if let Some(left) = s.and_then(|s| s.cooldown_left_ms) {
        ui.label(format!("判定前冷却还差 {left} 毫秒"));
    }
}

pub fn show(ui: &mut Ui, ops: &mut Ops) {
    filters(ui, ops);
    ui.separator();
    if ops.rows.is_empty() {
        ui.label("这份记录里没有操作。");
        return;
    }
    let height = ui.available_height() * 0.55;
    ScrollArea::both()
        .id_salt("list")
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| list(ui, ops));
    let Some(row) = ops.picked.and_then(|i| ops.rows.get(i)) else {
        return;
    };
    ui.separator();
    let kind = action_name(row.client.action);
    ui.strong(format!("#{} {kind}：{}", row.client.trace, row.verdict()));
    if let Some(note) = server_note(row, !ops.capture.server.is_empty()) {
        ui.colored_label(theme::POWER, note);
    }
    if row.steps.iter().any(Option::is_some) {
        timeline(ui, row);
        ui.add_space(6.);
    } else {
        ui.weak("这次操作没有可用的分段耗时。");
    }
    positions(ui, row);
}
