//! Selecting an amount and reviewing a plan are both read-only.
use super::*;
use egui::text::{CCursor, CCursorRange};

fn heading(p: &Painter, at: Pos2, detail: String) {
    let area = rect(at + vec2(0., 66.), 560., 58.);
    p.rect_filled(area, 9, TILE);
    let icon = area.left_center() + vec2(29., 0.);
    p.rect_filled(Rect::from_center_size(icon, vec2(38., 38.)), 6, INK);
    icons::gear(p, icon);
    text(
        p,
        area.left_center() + vec2(62., 0.),
        LEFT,
        "精密齿轮",
        18.,
        WHITE,
    );
    text(
        p,
        area.right_center() - vec2(18., 0.),
        RIGHT,
        detail,
        16.,
        MINT,
    );
}

fn footer(ui: &Ui, at: Pos2, previous: Panel, next: Option<Action>, label: &str) -> Option<Action> {
    let back = rect(at + vec2(0., 449.), 174., 43.);
    let submit = rect(at + vec2(188., 449.), 372., 43.);
    let back_label = if previous == Panel::Amount {
        "修改数量"
    } else {
        "取消"
    };
    if button(ui, back, ("back", previous), back_label, WHITE, true) {
        return Some(Action::Open(previous));
    }
    if button(ui, submit, ("next", previous), label, GOLD, next.is_some()) {
        return next;
    }
    None
}

fn change_quantity(ui: &Ui, at: Pos2, quantity: &mut String, sign: i32) {
    for (i, step) in [100, 1_000, 10_000].into_iter().enumerate() {
        let delta = sign * step;
        let label = format!(
            "{}{}",
            if delta > 0 { "+" } else { "-" },
            number(step as u64)
        );
        let area = rect(at + vec2(i as f32 * 145., 0.), 135., 38.);
        if button(ui, area, ("qty", delta), label, MINT, true) {
            let current = quantity.trim().parse::<i32>().unwrap_or(0);
            *quantity = current.saturating_add(delta).clamp(100, 30_000).to_string();
        }
    }
}

fn entry(hud: &mut Hud, ui: &mut Ui, at: Pos2) -> bool {
    let area = rect(at, 425., 48.);
    ui.painter().rect_filled(area, 8, shade(255));
    let input = egui::TextEdit::singleline(&mut hud.quantity)
        .font(FontId::proportional(23.))
        .text_color(WHITE)
        .frame(false)
        .margin(egui::Margin::symmetric(8, 8))
        .horizontal_align(egui::Align::Center)
        .desired_width(area.width())
        .char_limit(5);
    let response = ui.put(area, input);
    if std::mem::take(&mut hud.focus_amount) {
        response.request_focus();
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), response.id) {
            let range =
                CCursorRange::two(CCursor::new(0), CCursor::new(hud.quantity.chars().count()));
            state.cursor.set_char_range(Some(range));
            egui::TextEdit::store_state(ui.ctx(), response.id, state);
        }
    }
    let color = if response.has_focus() || response.hovered() {
        MINT
    } else {
        TILE
    };
    ui.painter()
        .rect_stroke(area, 8, (1., color), egui::StrokeKind::Inside);
    response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

pub(super) fn amount(hud: &mut Hud, ui: &mut Ui, at: Pos2) -> Option<Action> {
    heading(ui.painter(), at, "每批 100 件   /   上限 30,000 件".into());
    text(
        ui.painter(),
        at + vec2(280., 161.),
        MID,
        "输入件数或点击加减按钮",
        17.,
        WHITE,
    );
    change_quantity(ui, at + vec2(67., 190.), &mut hud.quantity, 1);
    change_quantity(ui, at + vec2(67., 298.), &mut hud.quantity, -1);
    let enter = entry(hud, ui, at + vec2(67., 239.));
    let n = hud.quantity.trim().parse::<u32>().unwrap_or_default();
    let valid = (100..=30_000).contains(&n) && n % 100 == 0;
    let hint = if valid {
        format!("共 {} 批    ·    按回车查看制作计划", n / 100)
    } else {
        "每单 100 至 30,000 件，数量须为 100 的倍数".into()
    };
    text(
        ui.painter(),
        at + vec2(280., 375.),
        MID,
        hint,
        15.,
        if valid { MINT } else { ALERT },
    );
    let next = valid.then_some(Action::Open(Panel::Confirm(n)));
    if enter {
        return next;
    }
    footer(ui, at, Panel::Orders, next, "下一步")
}

pub(super) fn confirm(ui: &Ui, at: Pos2, s: &Status<'_>, n: u32) -> Option<Action> {
    let p = ui.painter();
    let quantity = number(n.into());
    heading(p, at, format!("{quantity} 件    /    {} 批", n / 100));
    let Some(job) = s
        .plan
        .filter(|row| count(row, "units") == u64::from(n) && row["error"].is_null())
    else {
        let reason = s
            .plan
            .and_then(|j| j["error"].as_str())
            .unwrap_or("暂时无法生成计划，请返回重试");
        text(p, at + vec2(280., 264.), MID, reason, 16., ALERT);
        return footer(ui, at, Panel::Amount, None, "开始制作");
    };
    let missing = count(job, "shortage");
    let available = u64::from(n).saturating_sub(missing);
    let blocked = missing > 0 || job["eta_ms"].is_null();
    let label = if blocked {
        "加入队列"
    } else {
        "开始制作"
    };
    let rows = [
        ("从库存取用", "原料", number(available), WHITE),
        (
            "缺少",
            "原料",
            number(missing),
            if missing > 0 { ALERT } else { SOFT },
        ),
        ("待制作", "精密齿轮", quantity, GOLD),
    ];
    for (i, (name, material, value, color)) in rows.into_iter().enumerate() {
        let row = rect(at + vec2(0., 144. + i as f32 * 49.), 560., 44.);
        let fill = if color == ALERT {
            TILE.lerp_to_gamma(ALERT, 0.15)
        } else {
            TILE
        };
        p.rect_filled(row, 6, fill);
        text(p, row.left_center() + vec2(16., 0.), LEFT, name, 15., color);
        text(
            p,
            row.left_center() + vec2(208., 0.),
            LEFT,
            material,
            15.,
            SOFT,
        );
        text(
            p,
            row.right_center() - vec2(16., 0.),
            RIGHT,
            format!("{value} 件"),
            17.,
            color,
        );
    }
    let result = eta(job, s.view);
    let color = if blocked { ALERT } else { MINT };
    text(p, at + vec2(0., 323.), LEFT, "预计交付", 16., WHITE);
    text(p, at + vec2(560., 323.), RIGHT, result, 16., color);
    let hint = if missing > 0 {
        "原料补齐后才会整单预留。可先加入队列，再回仓库补料。"
    } else if blocked {
        "交期暂时未知。可先加入队列，处理阻塞后自动继续。"
    } else {
        "交期按游戏时间计算，已计入排在前面的订单。"
    };
    text(p, at + vec2(0., 373.), LEFT, hint, 14., SOFT);
    text(
        p,
        at + vec2(0., 402.),
        LEFT,
        "确认后才会提交订单。",
        14.,
        SOFT,
    );
    footer(
        ui,
        at,
        Panel::Amount,
        Some(Action::Command("order", n)),
        label,
    )
}
