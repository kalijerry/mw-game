//! `mw-hudlayout::Stage` 全域浮层宽屏与紧凑窄屏零重叠回归矩阵（Issue #3272）。
//!
//! 按 `client/desktop/src/overlay/` 既有几何与避让契约，在 6 组代表视口（宽屏 / 标准 /
//! 紧凑窄屏）验证全部常驻、动态与触屏浮层不越界、关键对零重叠，并核验输入阻断与焦点层级。

use mw_hudlayout::{Focus, Layer, Rect, Shift, Stage};

const HOTBAR_SLOT: f32 = mw_ui::hud::HOTBAR_SLOT;
const ART: f32 = mw_ui::hud::ART;
const XP_LIFT: f32 = mw_ui::hud::XP_LIFT;
const VITAL_CELLS: f32 = 9.0;

fn row_width(count: u32, pitch: f32) -> f32 {
    if count == 0 {
        0.0
    } else {
        ((count - 1) as f32 * pitch + VITAL_CELLS) * ART
    }
}

fn probe_rect(stage: &mut Stage, screen: Rect, card_h: f32, want_w: f32) -> Rect {
    let (mut below_y, mut group_left) = (12.0_f32, screen.right() - 12.0);
    for e in stage.entries() {
        if matches!(e.id, "minimap" | "coords" | "clock" | "net_badge") {
            below_y = below_y.max(e.rect.bottom() + 6.0);
            group_left = group_left.min(e.rect.x);
        }
    }
    let compact = screen.h < 560.0 || screen.w < 760.0;
    let w = if compact { want_w.min(248.0) } else { want_w }.min((screen.w - 24.0).max(120.0));
    let h = card_h.min((screen.h - 24.0).max(40.0));
    let right_edge = (screen.right() - 12.0).max(12.0 + w);
    let clear = |r: Rect| r.inside(&screen) && stage.entries().iter().all(|e| !r.overlaps(&e.rect));
    let right_slot = Rect::new(right_edge - w, below_y, w, h);
    let left_slot = Rect::new((group_left - 8.0 - w).max(12.0), 12.0, w, h);
    let want = if clear(right_slot) {
        right_slot
    } else if clear(left_slot) {
        left_slot
    } else {
        let center_right = stage
            .entries()
            .iter()
            .filter(|e| matches!(e.id, "look_card" | "elite_bar" | "peek"))
            .map(|e| e.rect.right())
            .fold(0.0_f32, f32::max);
        let nx = (center_right + 6.0).max(12.0);
        let nw = (right_edge - nx).clamp(80.0, w);
        let max_bottom = stage
            .entries()
            .iter()
            .filter(|e| {
                e.id.starts_with("touch_")
                    && e.rect.x < nx + nw
                    && e.rect.right() > nx
                    && e.rect.y > below_y
            })
            .map(|e| e.rect.y - 4.0)
            .fold(screen.bottom() - 12.0, f32::min);
        Rect::new(nx, below_y, nw, h.min((max_bottom - below_y).max(24.0)))
    };
    stage.place("probe_panel", Layer::Info, want, Shift::Left)
}

fn build_full_hud_stage(w: f32, h: f32) -> Stage {
    let screen = Rect::new(0.0, 0.0, w, h);
    let mut stage = Stage::new(screen, 4.0);
    let (cx, cy) = (w * 0.5, h * 0.5);
    let hw = 9.0 * HOTBAR_SLOT;
    let hb = Rect::new(cx - hw * 0.5, h - HOTBAR_SLOT - 8.0, hw, HOTBAR_SLOT);
    let icon = VITAL_CELLS * ART;
    let vy = hb.y - (XP_LIFT + 2.0 * ART) - icon;
    let (h_w, f_w, a_w) = (
        row_width(10, VITAL_CELLS - 1.0),
        row_width(10, VITAL_CELLS),
        row_width(10, VITAL_CELLS - 1.0),
    );
    // 对应 overlay/mod.rs 的 MINI_PX (96) × overlay/map_draw.rs 的 PIXEL (2.0)。
    let side = 192.0_f32.min(h * 0.3);
    let mini = Rect::new(w - side - 15.0, 9.0, side + 6.0, side + 6.0);
    let clock = Rect::new(w - 122.0, mini.bottom() + 6.0, 110.0, 48.0);
    let r = Rect::new;
    let cross = r(cx - 16.0, cy - 16.0, 32.0, 32.0);
    let air = r(hb.right() - a_w, vy - icon - ART, a_w, icon);
    let badge = r(w - 132.0, clock.bottom() + 5.0, 120.0, 20.0);
    for (id, layer, rect) in [
        ("crosshair", Layer::World, cross),
        ("hotbar", Layer::Hud, hb),
        ("hearts", Layer::Hud, r(hb.x, vy, h_w, icon)),
        ("armor", Layer::Hud, r(hb.x, vy - icon - ART, h_w, icon)),
        ("hunger", Layer::Hud, r(hb.right() - f_w, vy, f_w, icon)),
        ("air", Layer::Hud, air),
        ("look_card", Layer::Hud, r(cx - 90.0, 10.0, 180.0, 44.0)),
        ("minimap", Layer::Hud, mini),
        ("clock", Layer::Hud, clock),
        ("net_badge", Layer::Hud, badge),
        ("touch_0", Layer::Hud, r(w - 92.0, h - 112.0, 56.0, 56.0)),
        ("touch_1", Layer::Hud, r(w - 92.0, h - 184.0, 56.0, 56.0)),
        ("touch_2", Layer::Hud, r(w - 88.0 - side, 16.0, 56.0, 56.0)),
        ("touch_3", Layer::Hud, r(w - 88.0 - side, 88.0, 56.0, 56.0)),
    ] {
        stage.reserve(id, layer, rect);
    }

    let elite_w = (w - 32.0).clamp(160.0, 280.0);
    let elite = r(((w - elite_w) * 0.5).floor(), 10.0, elite_w, 42.0);
    let gw = 240.0_f32
        .min((mini.x - 24.0).max(80.0))
        .min((elite.x - 16.0).max(80.0));
    let mut put = |id, l, rect, d| {
        let _ = stage.place(id, l, rect, d);
    };
    put("goal_title", Layer::Info, r(12., 12., gw, 22.), Shift::Down);
    put("goal_body", Layer::Info, r(12., 38., gw, 46.), Shift::Down);
    put("elite_bar", Layer::Info, elite, Shift::Down);
    let _ = probe_rect(&mut stage, screen, 140.0, 320.0);
    let peek = r(cx - 80.0, 12.0, 160.0, 38.0);
    let status = r(12.0, h - 36.0, 120.0, 22.0);
    let hint = r(w - 140.0, h - 32.0, 128.0, 20.0);
    let dial = r(cx - 130.0, cy + 44.0, 260.0, 96.0);
    let notice = r(cx - 100.0, h - 130.0, 200.0, 28.0);
    for (id, layer, rect, dir) in [
        ("peek", Layer::Info, peek, Shift::Down),
        ("status", Layer::Info, status, Shift::Up),
        ("prompt_hint", Layer::Info, hint, Shift::Up),
        ("speed_dial", Layer::Info, dial, Shift::Down),
        ("notice", Layer::Toast, notice, Shift::Up),
    ] {
        let _ = stage.place(id, layer, rect, dir);
    }
    stage
}

fn find_entry(stage: &Stage, id: &str) -> Rect {
    stage
        .entries()
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.rect)
        .unwrap_or_else(|| panic!("missing stage entry: {id}"))
}

#[test]
fn full_hud_stage_matrix_is_in_bounds_and_disjoint_across_six_viewports() {
    let viewports = [
        (1920.0, 1080.0),
        (1280.0, 800.0),
        (960.0, 540.0),
        (844.0, 390.0),
        (720.0, 420.0),
        (640.0, 360.0),
    ];
    let pairs = [
        ("look_card", "elite_bar"),
        ("look_card", "peek"),
        ("elite_bar", "peek"),
        ("probe_panel", "minimap"),
        ("probe_panel", "clock"),
        ("probe_panel", "net_badge"),
        ("probe_panel", "look_card"),
        ("probe_panel", "elite_bar"),
        ("crosshair", "hotbar"),
        ("crosshair", "speed_dial"),
        ("goal_title", "crosshair"),
        ("goal_body", "crosshair"),
        ("goal_title", "minimap"),
        ("goal_body", "minimap"),
        ("hearts", "hotbar"),
        ("armor", "hearts"),
        ("hunger", "hotbar"),
        ("air", "hunger"),
        ("status", "hotbar"),
        ("status", "touch_0"),
        ("prompt_hint", "hotbar"),
        ("prompt_hint", "touch_0"),
        ("prompt_hint", "touch_1"),
        ("notice", "speed_dial"),
    ];
    for (w, h) in viewports {
        let stage = build_full_hud_stage(w, h);
        for e in stage.entries() {
            assert!(
                e.rect.x >= -1.0
                    && e.rect.y >= -1.0
                    && e.rect.right() <= w + 1.0
                    && e.rect.bottom() <= h + 1.0,
                "{w}x{h}: {} out of bounds: {:?}",
                e.id,
                e.rect
            );
        }
        for (a, b) in pairs {
            let (ra, rb) = (find_entry(&stage, a), find_entry(&stage, b));
            assert!(!ra.overlaps(&rb), "{w}x{h}: {a} {ra:?} overlaps {b} {rb:?}");
        }
    }
}

#[test]
fn stage_panel_modal_blocking_paint_order_and_focus_precedence() {
    let mut stage = build_full_hud_stage(640.0, 360.0);
    let panel = stage.place(
        "inventory",
        Layer::Panel,
        Rect::new(140.0, 40.0, 360.0, 260.0),
        Shift::Up,
    );
    let modal = stage.place(
        "confirm_modal",
        Layer::Modal,
        Rect::new(220.0, 120.0, 200.0, 110.0),
        Shift::Up,
    );
    assert!(panel.inside(&stage.screen()) && modal.inside(&stage.screen()));
    assert!(stage.covered(Layer::Hud, &find_entry(&stage, "crosshair")));
    assert!(stage.input_blocked_at(260.0, 160.0) && !stage.input_blocked_at(2.0, 2.0));
    assert_eq!(stage.topmost_at(260.0, 160.0).unwrap().id, "confirm_modal");

    let order: Vec<&str> = stage.paint_order().iter().map(|e| e.id).collect();
    let idx = |name: &str| order.iter().position(|&id| id == name).unwrap();
    assert!(idx("hotbar") < idx("inventory") && idx("inventory") < idx("confirm_modal"));

    let focus = Focus::new()
        .with(true, Layer::Hud, "hud")
        .with(true, Layer::Chat, "chat")
        .with(true, Layer::Panel, "inventory");
    assert!(focus.owned_by("inventory"));
    assert!(focus
        .with(true, Layer::Modal, "confirm_modal")
        .owned_by("confirm_modal"));
}
