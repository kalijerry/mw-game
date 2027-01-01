use mw_hudlayout::{Focus, Layer, Rect, Shift, Stage};

fn assert_rect_eq(actual: Rect, expected: Rect) {
    assert!(
        (actual.x - expected.x).abs() < 1e-4,
        "x: {actual:?} vs {expected:?}"
    );
    assert!(
        (actual.y - expected.y).abs() < 1e-4,
        "y: {actual:?} vs {expected:?}"
    );
    assert!(
        (actual.w - expected.w).abs() < 1e-4,
        "w: {actual:?} vs {expected:?}"
    );
    assert!(
        (actual.h - expected.h).abs() < 1e-4,
        "h: {actual:?} vs {expected:?}"
    );
}

#[test]
fn layer_ordering_and_input_blocking_contract() {
    let layers = [
        Layer::World,
        Layer::Hud,
        Layer::Info,
        Layer::Chat,
        Layer::Panel,
        Layer::Modal,
        Layer::Toast,
    ];
    for pair in layers.windows(2) {
        assert!(
            pair[0] < pair[1],
            "{:?} should be below {:?}",
            pair[0],
            pair[1]
        );
    }
    for layer in layers {
        let expected = matches!(layer, Layer::Panel | Layer::Modal);
        assert_eq!(
            layer.blocks_input(),
            expected,
            "unexpected blocks_input for {layer:?}"
        );
    }
}

#[test]
fn rect_geometry_edge_cases_and_clamping() {
    let base = Rect::new(10., 20., 30., 40.);
    assert_eq!(base.right(), 40.);
    assert_eq!(base.bottom(), 60.);

    // Half-open containment: top-left inclusive, right/bottom exclusive.
    assert!(base.contains(10., 20.));
    assert!(base.contains(39.99, 59.99));
    assert!(!base.contains(40., 20.));
    assert!(!base.contains(10., 60.));

    // Touching edges do not overlap.
    assert!(!base.overlaps(&Rect::new(40., 20., 10., 40.)));
    assert!(!base.overlaps(&Rect::new(10., 60., 30., 10.)));
    assert!(base.overlaps(&Rect::new(39.5, 59.5, 10., 10.)));

    assert_rect_eq(base.grow(5.), Rect::new(5., 15., 40., 50.));
    assert_rect_eq(base.grow(-5.), Rect::new(15., 25., 20., 30.));
    assert_rect_eq(base.moved(-3., 7.), Rect::new(7., 27., 30., 40.));

    // Inside tolerance check.
    let outer = Rect::new(100., 50., 200., 150.);
    assert!(Rect::new(99.9995, 50., 200., 150.).inside(&outer));
    assert!(!Rect::new(99.9, 50., 200., 150.).inside(&outer));

    // Oversized rect pins to outer top-left.
    let huge = Rect::new(250., 250., 500., 400.);
    assert_rect_eq(huge.clamped_into(&outer), Rect::new(100., 50., 500., 400.));

    // Normal rect outside negative-origin screen clamps cleanly inside.
    let neg_screen = Rect::new(-50., -20., 200., 100.);
    let out = Rect::new(140., -40., 40., 30.);
    assert_rect_eq(
        out.clamped_into(&neg_screen),
        Rect::new(110., -20., 40., 30.),
    );
}

#[test]
fn horizontal_shift_and_opposite_fallback() {
    let screen = Rect::new(0., 0., 300., 200.);
    let mut s = Stage::new(screen, 6.);
    s.reserve("minimap", Layer::Hud, Rect::new(20., 20., 80., 80.));

    // Enough room to shift right.
    let right = s.place(
        "tip_r",
        Layer::Info,
        Rect::new(60., 30., 50., 20.),
        Shift::Right,
    );
    assert_rect_eq(right, Rect::new(106., 30., 50., 20.));

    // Preferred left hits screen boundary, falls back to right.
    let fallback_r = s.place(
        "tip_l",
        Layer::Info,
        Rect::new(10., 60., 50., 20.),
        Shift::Left,
    );
    assert_rect_eq(fallback_r, Rect::new(106., 60., 50., 20.));

    // Preferred right blocked by right edge, falls back to left.
    s.reserve("dock", Layer::Hud, Rect::new(220., 120., 80., 60.));
    let fallback_l = s.place(
        "badge",
        Layer::Info,
        Rect::new(240., 130., 50., 20.),
        Shift::Right,
    );
    assert_rect_eq(fallback_l, Rect::new(164., 130., 50., 20.));
}

#[test]
fn full_block_keeps_clamped_original_position() {
    let screen = Rect::new(0., 0., 120., 80.);
    let mut s = Stage::new(screen, 4.);
    s.reserve("wall", Layer::Hud, screen);

    let placed = s.place(
        "note",
        Layer::Info,
        Rect::new(100., 60., 40., 30.),
        Shift::Up,
    );
    let expected = Rect::new(80., 50., 40., 30.);
    assert_rect_eq(placed, expected);
    assert_eq!(s.entries().len(), 2);
    assert_eq!(s.entries()[1].id, "note");
    assert_rect_eq(s.entries()[1].rect, expected);
}

#[test]
fn same_layer_dodge_on_nonzero_origin_screen() {
    let screen = Rect::new(100., 50., 200., 150.);
    let mut s = Stage::new(screen, 5.);
    assert_rect_eq(s.screen(), screen);

    let first = s.place("a", Layer::Info, Rect::new(120., 160., 60., 20.), Shift::Up);
    assert_rect_eq(first, Rect::new(120., 160., 60., 20.));

    let second = s.place("b", Layer::Info, Rect::new(120., 165., 60., 20.), Shift::Up);
    assert_rect_eq(second, Rect::new(120., 135., 60., 20.));
    assert!(!first.overlaps(&second));
    assert!(second.inside(&screen));
}

#[test]
fn covered_ignores_same_or_lower_layers_and_touching_edges() {
    let mut s = Stage::new(Rect::new(0., 0., 400., 300.), 0.);
    let probe = Rect::new(50., 50., 100., 60.);
    s.reserve("world", Layer::World, probe);
    s.reserve("hud", Layer::Hud, probe);
    s.reserve("touch", Layer::Panel, Rect::new(150., 50., 40., 60.));

    assert!(!s.covered(Layer::Hud, &probe));
    assert!(!s.covered(Layer::Info, &probe));

    s.reserve("modal", Layer::Modal, Rect::new(140., 50., 20., 20.));
    assert!(s.covered(Layer::Hud, &probe));
    assert!(s.covered(Layer::Panel, &probe));
    assert!(!s.covered(Layer::Modal, &probe));
    assert!(!s.covered(Layer::Toast, &probe));
}

#[test]
fn topmost_same_layer_tie_break_and_input_blocking_under_toast() {
    let mut s = Stage::new(Rect::new(0., 0., 400., 300.), 0.);
    s.reserve("hud", Layer::Hud, Rect::new(0., 0., 100., 100.));
    s.reserve("info_1", Layer::Info, Rect::new(0., 0., 50., 50.));
    s.reserve("info_2", Layer::Info, Rect::new(0., 0., 50., 50.));
    assert_eq!(s.topmost_at(0., 0.).map(|e| e.id), Some("info_2"));
    assert_eq!(s.topmost_at(50., 0.).map(|e| e.id), Some("hud"));
    assert!(s.topmost_at(100., 0.).is_none());
    assert!(!s.input_blocked_at(10., 10.));

    s.reserve("panel", Layer::Panel, Rect::new(10., 10., 60., 60.));
    s.reserve("toast", Layer::Toast, Rect::new(10., 10., 60., 60.));
    assert_eq!(s.topmost_at(20., 20.).map(|e| e.id), Some("toast"));
    assert!(s.input_blocked_at(20., 20.));
    assert!(!s.input_blocked_at(5., 5.));
}

#[test]
fn focus_same_layer_tie_break_and_closed_entries() {
    let f = Focus::new()
        .with(true, Layer::Panel, "inventory")
        .with(false, Layer::Modal, "confirm")
        .with(true, Layer::Panel, "crafting")
        .with(true, Layer::Chat, "chat");

    assert!(f.captured());
    assert_eq!(f.owner(), Some((Layer::Panel, "crafting")));
    assert!(f.owned_by("crafting"));
    assert!(!f.owned_by("inventory"));
    assert!(!f.owned_by("confirm"));
    assert!(!f.owned_by("chat"));
}

#[test]
fn stage_layout_and_paint_order_are_deterministic() {
    let run = || {
        let mut s = Stage::new(Rect::new(0., 0., 640., 360.), 4.);
        s.reserve("crosshair", Layer::World, Rect::new(316., 176., 8., 8.));
        s.reserve("hotbar", Layer::Hud, Rect::new(120., 316., 400., 40.));
        s.reserve("toast", Layer::Toast, Rect::new(200., 20., 240., 32.));
        s.place(
            "status",
            Layer::Info,
            Rect::new(130., 320., 140., 24.),
            Shift::Up,
        );
        s.place(
            "hint",
            Layer::Info,
            Rect::new(130., 290., 140., 24.),
            Shift::Up,
        );
        s.place(
            "chat",
            Layer::Chat,
            Rect::new(10., 200., 220., 110.),
            Shift::Up,
        );
        s.place(
            "panel",
            Layer::Panel,
            Rect::new(180., 60., 280., 220.),
            Shift::Down,
        );
        s
    };

    let a = run();
    let b = run();
    assert_eq!(a.entries(), b.entries());

    let order_a: Vec<_> = a.paint_order().iter().map(|e| (e.layer, e.id)).collect();
    let order_b: Vec<_> = b.paint_order().iter().map(|e| (e.layer, e.id)).collect();
    assert_eq!(order_a, order_b);
    assert_eq!(
        order_a,
        vec![
            (Layer::World, "crosshair"),
            (Layer::Hud, "hotbar"),
            (Layer::Info, "status"),
            (Layer::Info, "hint"),
            (Layer::Chat, "chat"),
            (Layer::Panel, "panel"),
            (Layer::Toast, "toast"),
        ]
    );

    for (x, y) in [(320., 180.), (200., 330.), (250., 30.), (5., 5.)] {
        assert_eq!(a.topmost_at(x, y), b.topmost_at(x, y));
        assert_eq!(a.input_blocked_at(x, y), b.input_blocked_at(x, y));
    }
}
