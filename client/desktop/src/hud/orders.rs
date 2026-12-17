use super::*;
use panels::button;

mod request;

const ROW_HEIGHT: f32 = 54.;

pub(super) fn draw(hud: &mut Hud, ui: &mut Ui, at: Pos2, s: &Status<'_>) -> Option<Action> {
    match s.panel {
        Panel::Amount => return request::amount(hud, ui, at),
        Panel::Confirm(units) => return request::confirm(ui, at, s, units),
        Panel::Orders => {}
        _ => return None,
    }
    let v = s.view;
    let p = ui.painter();
    let warehouse = count(v, "links") & 16 != 0;
    let mut result = product(ui, at, v, warehouse);
    let metrics = [
        ("实存原料", "raw"),
        ("已预留", "reserved"),
        ("可用原料", "available"),
        ("在途", "in_transit"),
        ("成品", "stock"),
        ("已领取", "collected"),
    ];
    p.rect_filled(rect(at + vec2(0., 145.), 560., 64.), 8, TILE);
    for (i, (label, key)) in metrics.into_iter().enumerate() {
        let center = at + vec2(47. + 93. * i as f32, 165.);
        text(p, center, MID, label, 13., SOFT);
        text(
            p,
            center + vec2(0., 24.),
            MID,
            number(count(v, key)),
            16.,
            WHITE,
        );
    }
    let room = count(v, "raw_capacity")
        .saturating_sub(count(v, "raw"))
        .min(10000);
    let supply = rect(at + vec2(0., 218.), 274., 34.);
    let label = format!("补充原料  +{}", number(room));
    if button(ui, supply, "supply", label, MINT, warehouse && room > 0) {
        result = Some(Action::Command("supply", room as u32));
    }
    let collect = supply.translate(vec2(286., 0.));
    if button(
        ui,
        collect,
        "collect",
        "领取全部成品",
        MINT,
        warehouse && count(v, "stock") > 0,
    ) {
        result = Some(Action::Command("collect", 0));
    }
    equipment(ui, at, s, &mut result);
    let jobs = tickets(v);
    let title = format!("订单记录   {}", jobs.len());
    text(p, at + vec2(0., 365.), LEFT, title, 16., WHITE);
    let more = if jobs.len() > 1 {
        "滚轮查看更多    ·    "
    } else {
        ""
    };
    let tip = format!(
        "{more}成品仓  {} / {}",
        number(count(v, "stock")),
        number(count(v, "capacity"))
    );
    text(p, at + vec2(560., 365.), RIGHT, tip, 13., SOFT);
    let area = rect(at + vec2(0., 383.), 560., 113.);
    if jobs.is_empty() {
        text(
            p,
            area.center(),
            MID,
            "选择精密齿轮，点击制作来下达第一笔订单",
            16.,
            SOFT,
        );
    } else {
        if jobs.len() == 1 {
            let tip = "取消订单后，已开工的批次会继续生产，成品转入公共库存。";
            text(p, area.left_bottom() - vec2(0., 22.), LEFT, tip, 14., SOFT);
        }
        let mut rows = ui.new_child(egui::UiBuilder::new().max_rect(area));
        egui::ScrollArea::vertical()
            .id_salt("jobs")
            .auto_shrink([false; 2])
            .show_rows(&mut rows, ROW_HEIGHT, jobs.len(), |ui, range| {
                for i in range {
                    if let Some(action) = ticket(ui, &jobs[jobs.len() - 1 - i], v) {
                        result = Some(action);
                    }
                }
            });
    }
    result
}

fn product(ui: &Ui, at: Pos2, v: &Value, warehouse: bool) -> Option<Action> {
    let slot = rect(at + vec2(0., 65.), 386., 49.);
    let p = ui.painter();
    let response = ui
        .interact(slot, ui.id().with("gear"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let stock = count(v, "stock") as u32;
    let border = if response.hovered() { MINT } else { TILE };
    p.rect(slot, 8, TILE, (1., border), egui::StrokeKind::Inside);
    let icon = slot.left_center() + vec2(25., 0.);
    p.rect_filled(Rect::from_center_size(icon, vec2(34., 34.)), 5, INK);
    icons::gear(p, icon);
    text(
        p,
        slot.left_center() + vec2(54., 0.),
        LEFT,
        "精密齿轮",
        17.,
        WHITE,
    );
    let info = if stock == 0 {
        "可制作".into()
    } else {
        format!("库存  {} 件", number(stock.into()))
    };
    text(
        p,
        slot.right_center() - vec2(14., 0.),
        RIGHT,
        info,
        15.,
        MINT,
    );
    let hint = if stock == 0 {
        "点击齿轮或制作按钮，选择需要生产的数量"
    } else if !warehouse {
        "缺少仓库，放回仓库后即可取货。中键选择制作。"
    } else {
        "左键取 100 件    右键取 50 件    Shift + 左键全部取出    中键制作"
    };
    text(p, at + vec2(0., 129.), LEFT, hint, 13., SOFT);
    let craft = rect(at + vec2(398., 65.), 162., 49.);
    if button(ui, craft, "craft", "制作", GOLD, true)
        || response.middle_clicked()
        || (stock == 0 && response.clicked())
    {
        return Some(Action::Open(Panel::Amount));
    }
    if warehouse && stock > 0 {
        let amount = if response.secondary_clicked() {
            50.min(stock)
        } else if response.clicked() {
            if ui.input(|i| i.modifiers.shift) {
                0
            } else {
                100.min(stock)
            }
        } else {
            return None;
        };
        return Some(Action::Command("collect", amount));
    }
    None
}

fn equipment(ui: &Ui, at: Pos2, s: &Status<'_>, result: &mut Option<Action>) {
    let v = s.view;
    let press = 100 * count(v, "press_progress_ms") / count(v, "press_duration_ms").max(1);
    let assembly = 100 * count(v, "assembly_progress_ms") / count(v, "assembly_duration_ms").max(1);
    let queue = count(v, "waiting");
    let a = count(v, "pressing");
    let b = count(v, "assembling");
    let line = format!("冲压 {a} 件  {press}%     待装配 {queue} 件     装配 {b} 件  {assembly}%");
    text(ui.painter(), at + vec2(0., 277.), LEFT, line, 14., WHITE);
    let bits = count(v, "links");
    let (signal, color) = if bits & 16 == 0 {
        ("缺少仓库", ALERT)
    } else if !s.power {
        ("总电源关闭", ALERT)
    } else if bits & 3 != 3 {
        ("检查电缆", ALERT)
    } else if bits & 12 != 12 {
        ("检查运输管", ALERT)
    } else if v["press_auto"] == false || v["assembly_auto"] == false {
        ("自动输出已关", GOLD)
    } else if count(v, "stock") >= count(v, "capacity") {
        ("成品仓已满", GOLD)
    } else {
        ("线路正常", MINT)
    };
    text(
        ui.painter(),
        at + vec2(560., 277.),
        RIGHT,
        signal,
        14.,
        color,
    );
    let power = if s.power {
        "关闭电源"
    } else {
        "接通电源"
    };
    let pause = if s.paused {
        "继续生产"
    } else {
        "暂停生产"
    };
    let speed = format!("生产倍率  {}×", s.speed);
    let actions = [
        (power, Action::TogglePower),
        (pause, Action::TogglePause),
        (&speed, Action::CycleSpeed),
    ];
    for (i, (label, cmd)) in actions.into_iter().enumerate() {
        let bounds = rect(at + vec2(i as f32 * 190., 300.), 180., 34.);
        if button(ui, bounds, cmd, label, WHITE, true) {
            *result = Some(cmd);
        }
    }
}

fn ticket(ui: &mut Ui, job: &Value, v: &Value) -> Option<Action> {
    let size = vec2(ui.available_width() - 10., ROW_HEIGHT);
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if !ui.is_rect_visible(r) {
        return None;
    }
    let p = ui.painter();
    let id = count(job, "id") as u32;
    let (label, color) = status(job);
    let qty = number(count(job, "delivered"));
    let units = number(count(job, "units"));
    let progress = format!("{qty} / {units} 件");
    p.rect_filled(r, 8, TILE);
    let at = r.min + vec2(12., 16.);
    text(p, at, LEFT, format!("#{id}    精密齿轮"), 15., WHITE);
    text(p, at + vec2(133., 0.), LEFT, label, 14., color);
    text(p, at + vec2(0., 22.), LEFT, progress, 13., SOFT);
    text(p, at + vec2(415., 22.), RIGHT, eta(job, v), 13., WHITE);
    meter(p, rect(at + vec2(218., -3.), 197., 6.), job, GOLD);
    let cancel = rect(r.right_center() - vec2(104., 17.), 92., 34.);
    if active(job) && button(ui, cancel, ("cancel", id), "取消订单", ALERT, true) {
        return Some(Action::Command("cancel", id));
    }
    None
}
