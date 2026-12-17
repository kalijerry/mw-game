//! The freight overlay only reads the transport snapshot. All rates below
//! describe capacity in game time, independent of the selected time scale.
use super::*;

pub(super) fn draw(ctx: &Context, s: &Status<'_>) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let screen = ctx.screen_rect();
    let inset = (screen.width() * 0.019).clamp(12., 28.);
    let f = &s.view["freight"];
    flow(&p, screen.min + vec2(inset, inset), f, s.paused);
    supplies(
        &p,
        screen.right_top() + vec2(-inset, inset),
        f,
        s.speed,
        s.paused,
    );
    let bar = screen.center_bottom() - vec2(0., 81.);
    card(
        &p,
        Rect::from_center_size(bar, vec2(452., 80.)),
        12,
        shade(236),
    );
    for i in 0..2 {
        let at = bar + vec2(-219. + i as f32 * 222., -33.);
        slot(&p, at, i, s.selected == i, f);
    }
    let hint = if s.flying {
        "空格 上升    Shift 下降    F 退出飞行    滚轮 切换管道    靠近自动拾取"
    } else {
        "WASD 移动    左键 拆管    右键 放置或使用    滚轮 切换管道    靠近自动拾取"
    };
    play::chip(&p, bar + vec2(0., 59.), hint, 13., WHITE);
    let (label, color) = target(f, s.locked);
    play::chip(&p, bar - vec2(0., 65.), &label, 14., color);
    if !s.toast.is_empty() {
        play::chip(&p, bar - vec2(0., 104.), s.toast, 15., MINT);
    }
}

fn target(f: &Value, locked: bool) -> (String, Color) {
    if !locked {
        return ("点击画面开始操作    ·    Esc 打开菜单".into(), GOLD);
    }
    match f["target"].as_str() {
        Some("source") => (
            "发货箱    右键 放入随身散货    Shift + 右键 贴面放管".into(),
            GOLD,
        ),
        Some("sink") => (
            "收货箱    右键 取走货物    Shift + 右键 贴面放管".into(),
            MINT,
        ),
        Some(kind @ ("open" | "sealed")) => {
            let (name, action, tint) = if kind == "open" {
                ("普通管", "拆下后货物散落", GOLD)
            } else {
                ("密封管", "拆下后保留管内货物", MINT)
            };
            let rate = count(f, "target_rate");
            let cargo = count(f, "target_cargo");
            let line = format!("{name}    {rate} 件/秒    ·    管内 {cargo} 件    ·    {action}");
            (line, tint)
        }
        _ if count(f, "drops") > 0 => ("走近掉落物可拾取管件和货物".into(), GOLD),
        _ => ("对准方块表面放管    ·    连接发货箱与收货箱".into(), WHITE),
    }
}

fn flow(p: &Painter, at: Pos2, f: &Value, paused: bool) {
    let n = |key| count(f, key);
    let (state, color) = if paused {
        ("已暂停", GOLD)
    } else if n("rate") == 0 {
        ("线路断开", ALERT)
    } else if n("sink") >= n("capacity") {
        ("收货箱已满", ALERT)
    } else if n("source") + n("active_cargo") == 0 {
        ("等待装货", GOLD)
    } else {
        ("输送中", MINT)
    };
    card(p, rect(at, 304., 149.), 12, shade(232));
    icons::logo(p, at + vec2(28., 25.));
    text(p, at + vec2(53., 25.), LEFT, "管道运输", 19., WHITE);
    let r = text(p, at + vec2(287., 25.), RIGHT, state, 14., color);
    p.circle_filled(r.left_center() - vec2(10., 0.), 3.5, color);
    let labels = [
        ("发货箱", n("source"), GOLD),
        ("管内", n("transit"), WHITE),
        ("收货箱", n("sink"), MINT),
    ];
    for (i, (key, value, tint)) in labels.into_iter().enumerate() {
        let origin = at + vec2(52. + i as f32 * 100., 59.);
        text(p, origin, MID, key, 13., SOFT);
        let value = if i == 2 {
            format!("{value}/{}", n("capacity"))
        } else {
            value.to_string()
        };
        text(p, origin + vec2(0., 25.), MID, value, 21., tint);
        if i < 2 {
            let point = origin + vec2(53., 16.);
            for h in [-5., 5.] {
                p.line_segment(
                    [point - vec2(5., h), point],
                    (2., TILE.lerp_to_gamma(SOFT, 0.5)),
                );
            }
        }
    }
    p.rect_filled(rect(at + vec2(16., 106.), 272., 1.), 0, TILE);
    let rate = format!("线路上限   {} 件/秒", n("rate"));
    text(p, at + vec2(16., 127.), LEFT, rate, 14., WHITE);
    let note = if n("rate") == 0 {
        "检查缺口".into()
    } else {
        format!("{} 段管道", n("segments"))
    };
    text(p, at + vec2(287., 127.), RIGHT, note, 14., SOFT);
}

fn supplies(p: &Painter, at: Pos2, f: &Value, speed: u32, paused: bool) {
    let start = at - vec2(298., 0.);
    card(p, rect(start, 298., 42.), 11, shade(226));
    let speed = format!("{speed}×");
    let keys = [
        ("P", if paused { "继续" } else { "暂停" }),
        ("T", &speed),
        ("K", "保存"),
        ("Esc", "菜单"),
    ];
    for (i, (key, label)) in keys.into_iter().enumerate() {
        let x = start + vec2(12. + i as f32 * 69., 21.);
        let w = if key == "Esc" { 34. } else { 22. };
        p.rect_filled(rect(x - vec2(0., 11.), w, 22.), 5, TILE);
        text(p, x + vec2(w * 0.5, 0.), MID, key, 13., WHITE);
        text(p, x + vec2(w + 6., 0.), LEFT, label, 14., SOFT);
    }
    let x = start + vec2(0., 51.);
    let n = |key| count(f, key);
    let items = format!(
        "随身散货  {} 件     ·     管内封存  {} 件",
        n("loose"),
        n("packed")
    );
    card(p, rect(x, 298., 39.), 10, shade(222));
    text(p, x + vec2(149., 19.), MID, items, 14., WHITE);
    if n("drops") != 0 {
        let line = format!(
            "地面    {} 根管道    ·    {} 件货物",
            n("drops"),
            n("ground")
        );
        card(p, rect(x + vec2(0., 48.), 298., 39.), 10, shade(222));
        text(p, x + vec2(149., 67.), MID, line, 14., GOLD);
    }
}

fn slot(p: &Painter, at: Pos2, index: usize, on: bool, f: &Value) {
    let sealed = index == 1;
    let (key, label, action, tint) = if sealed {
        ("sealed", "密封管", "封存", MINT)
    } else {
        ("open", "普通管", "散落", GOLD)
    };
    let stock = count(f, key);
    let rate = count(f, if sealed { "sealed_rate" } else { "open_rate" });
    let note = format!("{rate} 件/秒   ·   {action}");
    let bg = if on {
        TILE.lerp_to_gamma(tint, 0.16)
    } else {
        TILE
    };
    let edge = if on {
        Stroke::new(2., tint)
    } else {
        Stroke::NONE
    };
    p.rect(rect(at, 216., 66.), 8, bg, edge, egui::StrokeKind::Inside);
    let key = at + vec2(16., 16.);
    p.rect_filled(Rect::from_center_size(key, vec2(18., 18.)), 4, INK);
    text(p, key, MID, index + 1, 12., tint);
    pipe(p, at + vec2(31., 24.), sealed, tint);
    text(p, at + vec2(84., 20.), LEFT, label, 16., WHITE);
    let stock_color = if stock == 0 { ALERT } else { tint };
    text(
        p,
        at + vec2(202., 20.),
        RIGHT,
        format!("×{stock}"),
        16.,
        stock_color,
    );
    text(p, at + vec2(84., 45.), LEFT, note, 13., SOFT);
}

fn pipe(p: &Painter, origin: Pos2, sealed: bool, tint: Color) {
    let pixel = |x, y, w, h, color| {
        p.rect_filled(rect(origin + vec2(x, y), w, h), 0, color);
    };
    pixel(0., 2., 42., 16., INK);
    pixel(1., 3., 40., 11., SOFT);
    pixel(2., 6., 38., 6., TILE);
    if sealed {
        pixel(13., 3., 16., 11., tint);
        pixel(13., 3., 16., 2., WHITE);
        pixel(16., 7., 10., 4., INK);
    } else {
        for x in [14., 22.] {
            pixel(x, 5., 6., 6., tint);
            pixel(x, 5., 6., 2., WHITE);
        }
    }
    for x in [4., 30.] {
        pixel(x, -2., 8., 23., INK);
        pixel(x + 1., 0., 6., 17., tint);
        pixel(x + 1., 2., 6., 3., WHITE);
        pixel(x + 1., 13., 6., 3., tint.gamma_multiply(0.65));
    }
}

#[test]
fn freight_hud_uses_local_counts_and_never_shows_the_order_book() {
    let view = serde_json::json!({"freight": {
        "rate": 7, "source": 48, "sink": 64, "capacity": 64, "transit": 16,
        "open": 5, "sealed": 3, "loose": 12, "packed": 4, "ground": 3, "drops": 1,
        "target": "sealed", "target_cargo": 3, "target_rate": 8, "segments": 5,
        "open_rate": 7, "sealed_rate": 8, "active_cargo": 16
    }});
    let f = &view["freight"];
    let input = egui::RawInput {
        screen_rect: Some(rect(Pos2::ZERO, 960., 600.)),
        ..Default::default()
    };
    let output = Context::default().run(input, |ctx| {
        let p = ctx.layer_painter(egui::LayerId::background());
        flow(&p, pos2(20., 20.), f, false);
        supplies(&p, pos2(940., 20.), f, 1, false);
        play::chip(&p, pos2(480., 420.), &target(f, true).0, 14., WHITE);
    });
    let labels: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    let labels = labels.join("\n");
    for expected in [
        "收货箱已满",
        "64/64",
        "管内 3 件",
        "8 件/秒",
        "7 件/秒",
        "线路上限",
        "1 根管道",
    ] {
        assert!(labels.contains(expected), "missing {expected}");
    }
    assert!(!labels.contains("订单"));
}
