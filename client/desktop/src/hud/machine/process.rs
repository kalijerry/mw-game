use super::*;

/// An active batch has exactly one owner. At 100% it moves from the
/// in-process display to the retained output slot until accepted downstream.
struct Batch {
    units: u64,
    progress: u64,
    duration: u64,
    auto: bool,
    blocker: Option<&'static str>,
}

impl Batch {
    fn read(view: &Value, block: Block) -> Self {
        let (units, progress, duration) = if block == Block::Press {
            ("pressing", "press_progress_ms", "press_duration_ms")
        } else {
            ("assembling", "assembly_progress_ms", "assembly_duration_ms")
        };
        let blocker = if block == Block::Press {
            &view["press_output_blocker"]
        } else {
            &view["assembly_output_blocker"]
        };
        let blocker = match blocker.as_str() {
            Some("pipe_broken") => Some("运输管未连通"),
            Some("queue_full") => Some("等待下游腾出空间"),
            Some("warehouse_missing") => Some("缺少仓库"),
            Some("output_broken") => Some("入库管未连通"),
            Some("warehouse_full") => warehouse_warning(view),
            Some(_) => Some("无法输出"),
            None => None,
        };
        Self {
            units: count(view, units),
            progress: count(view, progress),
            duration: count(view, duration).max(1),
            auto: automatic(view, block),
            blocker,
        }
    }

    fn ready(&self) -> bool {
        self.units > 0 && self.progress >= self.duration
    }

    fn can_eject(&self) -> bool {
        self.ready() && !self.auto && self.blocker.is_none()
    }

    fn status(&self, s: &Status<'_>, press: bool, live: bool) -> (&'static str, Color) {
        let v = s.view;
        let links = count(v, "links");
        if self.ready() {
            if let Some(reason) = self.blocker {
                return (reason, ALERT);
            }
            return if self.can_eject() {
                ("点击输出槽送出本批", GOLD)
            } else {
                ("等待自动输出", GOLD)
            };
        }
        if s.paused {
            return ("生产暂停", GOLD);
        }
        if !live {
            return (
                if s.power {
                    "检查电缆和供电面"
                } else {
                    "总电源关闭"
                },
                ALERT,
            );
        }
        if self.units > 0 {
            return ("加工中", MINT);
        }
        if !press && links & 4 == 0 {
            return ("运输管未连通", ALERT);
        }
        if press && links & 16 == 0 {
            return ("缺少仓库", ALERT);
        }
        if press && v["blocked_reason"] == "raw_shortage" {
            return ("原料不足", ALERT);
        }
        if tickets(v).iter().any(active) || count(v, "in_transit") > 0 {
            ("等待进料", SOFT)
        } else {
            ("空闲", SOFT)
        }
    }
}

pub(super) fn draw(ui: &Ui, at: Pos2, s: &Status<'_>, block: Block) -> Option<Action> {
    let p = ui.painter();
    let v = s.view;
    let batch = Batch::read(v, block);
    let press = block == Block::Press;
    let live = count(v, "links") & (if press { 1 } else { 2 }) != 0;
    let (status, color) = batch.status(s, press, live);
    card(p, rect(at + vec2(0., 73.), 560., 222.), 12, TILE);
    icons::block(p, at + vec2(35., 105.), 36., block);
    text(p, at + vec2(65., 105.), LEFT, status, 16., color);
    lamp(
        p,
        at + vec2(536., 105.),
        if live { "已供电" } else { "未供电" },
        live,
    );
    let (input, output) = if press {
        ("原料", "冲压件")
    } else {
        ("冲压件", "精密齿轮")
    };
    let (left, right) = if batch.ready() {
        (0, batch.units)
    } else {
        (batch.units, 0)
    };
    slot(ui, at + vec2(104., 194.), input, left, false);
    let clicked = slot(ui, at + vec2(456., 194.), output, right, batch.can_eject());
    let middle = at + vec2(280., 192.);
    let f = (batch.progress as f32 / batch.duration as f32).min(1.);
    let icon = |p: &Painter, color| {
        p.rect_filled(rect(middle - vec2(84., 6.), 145., 12.), 2, color);
        let points = [vec2(60., -16.), vec2(84., 0.), vec2(60., 16.)];
        p.add(egui::Shape::convex_polygon(
            points.map(|v| middle + v).to_vec(),
            color,
            Stroke::NONE,
        ));
    };
    icon(p, INK);
    if f > 0. {
        let area = rect(middle - vec2(84., 16.), 168. * f, 32.);
        icon(&p.with_clip_rect(area), GOLD);
    }
    let percent = format!("{}%", batch.progress * 100 / batch.duration);
    text(p, middle - vec2(0., 33.), MID, percent, 19., WHITE);
    let seconds = |ms: u64| format!("{}.{}", ms / 1000, ms / 100 % 10);
    let time = format!(
        "{} / {} 秒",
        seconds(batch.progress),
        seconds(batch.duration)
    );
    text(p, middle + vec2(0., 35.), MID, time, 14., SOFT);
    let mode = if batch.auto {
        "自动输出已开启"
    } else {
        "自动输出已关闭"
    };
    text(
        p,
        at + vec2(280., 268.),
        MID,
        mode,
        14.,
        if batch.auto { MINT } else { GOLD },
    );
    let metrics = if press {
        [
            ("预留原料", "reserved"),
            ("运输途中", "in_transit"),
            ("等待装配", "waiting"),
        ]
    } else {
        [
            ("运输途中", "in_transit"),
            ("等待装配", "waiting"),
            ("仓库成品", "stock"),
        ]
    };
    for (i, (label, key)) in metrics.into_iter().enumerate() {
        let pos = at + vec2(i as f32 * 190., 314.);
        p.rect_filled(rect(pos, 180., 94.), 9, TILE);
        text(p, pos + vec2(90., 26.), MID, label, 14., SOFT);
        text(
            p,
            pos + vec2(90., 59.),
            MID,
            number(count(v, key)),
            23.,
            WHITE,
        );
    }
    clicked.then_some(Action::EjectOnce)
}

fn slot(ui: &Ui, at: Pos2, item: &str, units: u64, manual: bool) -> bool {
    let p = ui.painter();
    let area = Rect::from_center_size(at, vec2(84., 84.));
    let action = if manual {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let response = ui.interact(area, ui.id().with(("slot", item)), action);
    let hint = if manual {
        "点击送出一批"
    } else if item == "原料" {
        "已投入本批的原料"
    } else {
        "当前设备内的物品"
    };
    let response = response.on_hover_text(format!("{item}    {} 件\n{hint}", number(units)));
    let edge = if manual {
        GOLD
    } else if units > 0 {
        MINT
    } else {
        SOFT.gamma_multiply(0.32)
    };
    let fill = if manual && response.hovered() {
        TILE
    } else {
        INK
    };
    p.rect(area, 8, fill, (1.5, edge), egui::StrokeKind::Inside);
    let center = at - vec2(0., 10.);
    if units > 0 {
        match item {
            "精密齿轮" => icons::gear(p, center),
            "原料" => icons::block(p, center, 38., Block::Plate),
            _ => {
                p.circle_filled(center, 15., SOFT);
                p.circle_stroke(center, 11., (2., WHITE));
                p.circle_filled(center, 4., INK);
            }
        }
        text(p, at + vec2(0., 24.), MID, number(units), 15., WHITE);
    } else {
        text(p, at, MID, "空", 15., SOFT);
    }
    text(p, at + vec2(0., 64.), MID, item, 15., WHITE);
    manual
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
}
