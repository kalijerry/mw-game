//! 绘制原语序列化、裁切栈闭合、`SkinSpan` 合并保留与嵌套交集单元测试。

use mw_items::ItemId;

use super::{
    Align, Color, Corners, DrawCmd, DrawList, FontStyle, GradientDir, IconKind, Rect, Shadow,
};
use crate::skin::Look;

#[test]
fn all_draw_cmd_variants_round_trip_through_json() {
    let mut list = DrawList::default();
    let r = Rect::new(10.0, 20.0, 120.0, 48.0);
    list.fill(r, Color::rgb(0x172027));
    list.frame(r, Color::rgb(0x0e1418), 1.0);
    list.fill_rounded(r, Corners::all(4.0), Color::rgb(0x232f39));
    list.frame_rounded(r, Corners::top(6.0), Color::rgb(0xe48b3c), 1.5);
    list.gradient(
        r,
        Corners::all(4.0),
        GradientDir::Linear {
            from: [0.0, 0.0],
            to: [1.0, 1.0],
        },
        Color::rgb(0x1c232a),
        Color::rgb(0x10171d),
    );
    list.shadow(r, Shadow::floating(Corners::all(6.0)));
    list.highlight_edge(r, Corners::all(6.0), Color(116, 144, 164, 89));
    list.with_clip(r, |out| {
        out.polyline(
            vec![[12.0, 24.0], [40.0, 36.0], [80.0, 28.0]],
            Color::rgb(0x35d2e0),
            2.0,
            false,
        );
        out.arc(
            [50.0, 40.0],
            16.0,
            0.0,
            std::f32::consts::PI,
            Color::rgb(0xe8b93c),
            2.0,
        );
        out.sector(
            [50.0, 40.0],
            8.0,
            18.0,
            0.0,
            std::f32::consts::FRAC_PI_2,
            Color::rgb(0x5ac278),
        );
        out.icon(
            Rect::new(16.0, 24.0, 16.0, 16.0),
            IconKind::Power,
            Color::rgb(0xe8b93c),
        );
        out.styled_text(
            40.0,
            28.0,
            "128.4 kW",
            12.5,
            FontStyle::MonoNumeric,
            Some(90.0),
            Color::rgb(0xece7dc),
            Align::Right,
        );
        out.item(
            Rect::new(88.0, 24.0, 24.0, 24.0),
            ItemId(42),
            Color::rgb(0xe48b3c),
        );
    });

    assert!(list.clips_balanced());
    let json = serde_json::to_string(&list.cmds).expect("DrawCmd 必须支持序列化");
    let back: Vec<DrawCmd> = serde_json::from_str(&json).expect("DrawCmd 必须支持反序列化");
    assert_eq!(back, list.cmds);
}

#[test]
fn clip_balance_detects_nested_valid_and_unbalanced_stacks() {
    let mut ok = DrawList::default();
    let outer = Rect::new(0.0, 0.0, 200.0, 100.0);
    let inner = Rect::new(20.0, 10.0, 120.0, 80.0);
    ok.with_clip(outer, |out| {
        out.with_clip(inner, |out| {
            out.fill(inner, Color::rgb(0x172027));
        });
    });
    assert!(ok.clips_balanced());
    assert_eq!(outer.intersect(inner), Some(inner));
    assert_eq!(outer.intersect(Rect::new(250.0, 0.0, 10.0, 10.0)), None);

    let mut unclosed = DrawList::default();
    unclosed.push_clip(outer);
    assert!(!unclosed.clips_balanced());

    let mut underflow = DrawList::default();
    underflow.pop_clip();
    underflow.push_clip(outer);
    assert!(!underflow.clips_balanced());
}

#[test]
fn append_and_append_shifted_preserve_skin_spans_and_shift_new_primitives() {
    let mut base = DrawList::default();
    base.fill(Rect::new(0.0, 0.0, 10.0, 10.0), Color::rgb(0x172027));

    let mut child = DrawList {
        look: Look::Dark,
        ..Default::default()
    };
    let panel = Rect::new(40.0, 20.0, 100.0, 60.0);
    child.skin("panel", panel, |out| {
        out.fill_rounded(panel, Corners::all(6.0), Color::rgb(0x172027));
        out.polyline(
            vec![[50.0, 30.0], [80.0, 40.0]],
            Color::rgb(0xe48b3c),
            1.0,
            false,
        );
        out.arc([60.0, 35.0], 10.0, 0.0, 1.0, Color::rgb(0x4aa3e8), 1.0);
    });

    let mut non_shifted = base.clone();
    non_shifted.append(child.clone());
    assert_eq!(non_shifted.skins.len(), 1);
    assert_eq!(non_shifted.skins[0].start, 1);
    assert_eq!(non_shifted.skins[0].end, 4);
    assert_eq!(non_shifted.skins[0].rect, panel);

    let mut shifted = base;
    shifted.append_shifted(child, -12.0, 400.0);
    assert_eq!(shifted.skins.len(), 1);
    assert_eq!(shifted.skins[0].start, 1);
    assert_eq!(shifted.skins[0].end, 4);
    assert_eq!(shifted.skins[0].rect.x, 28.0);
    match &shifted.cmds[2] {
        DrawCmd::Polyline { points, .. } => assert_eq!(points[0][0], 38.0),
        other => panic!("expected Polyline, got {other:?}"),
    }
    match &shifted.cmds[3] {
        DrawCmd::Arc { center, .. } => assert_eq!(center[0], 48.0),
        other => panic!("expected Arc, got {other:?}"),
    }
}

#[test]
fn semantics_sideband_is_disabled_by_default_and_shifts_on_append() {
    use super::semantics::{UiNodeHint, UiRole};

    let mut off = DrawList::default();
    assert!(off.semantics.is_none());
    let mut invoked = false;
    off.hint(|| {
        invoked = true;
        UiNodeHint::new(UiRole::Button, "skip", Rect::new(1.0, 2.0, 30.0, 20.0))
    });
    assert!(!invoked);
    assert!(off.semantics.is_none());
    assert!(off.hints().is_empty());

    let mut child = DrawList::default();
    child.set_collect_semantics(true);
    child.hint(|| UiNodeHint::new(UiRole::Button, "确认", Rect::new(20.0, 10.0, 80.0, 28.0)));
    assert_eq!(child.hints().len(), 1);

    let mut merged = DrawList::default();
    merged.append_shifted(child, 15.0, 400.0);
    assert_eq!(merged.hints().len(), 1);
    assert_eq!(merged.hints()[0].label, "确认");
    assert_eq!(merged.hints()[0].rect.x, 35.0);
    merged.clear();
    assert!(merged.hints().is_empty());
}
