//! 新绘制原语纯 `Mesh` 转译、裁切栈、`GuiSkin` 递增修订号与 `EguiTextMeasure` 集成测试。

use egui::epaint::Primitive;
use egui::{pos2, vec2, Id, LayerId, Order, RawInput, Rect, Vec2};
use mw_ui::draw::{
    Align, Color, Corners, DrawList, FontStyle, GradientDir, IconKind, Rect as UiRect, Shadow,
};
use mw_ui::measure::TextMeasure;
use mw_ui::skin::Look;
use mw_uipaint::{paint, EguiTextMeasure, FlatIcons, GuiSkin, PaintCache};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn layer() -> LayerId {
    LayerId::new(Order::Foreground, Id::new("primitives-test"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("mw-uipaint-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(dir.join("textures/gui")).unwrap();
    dir
}

fn build_all_primitives_list() -> DrawList {
    let mut list = DrawList::default();
    let r = UiRect::new(20.0, 20.0, 160.0, 60.0);
    list.shadow(r, Shadow::floating(Corners::all(6.0)));
    list.fill_rounded(r, Corners::all(6.0), Color::rgb(0x172027));
    list.gradient(
        UiRect::new(24.0, 24.0, 152.0, 24.0),
        Corners::all(4.0),
        GradientDir::Horizontal,
        Color::rgb(0x1c232a),
        Color::rgb(0x232f39),
    );
    list.gradient(
        UiRect::new(24.0, 50.0, 152.0, 10.0),
        Corners::ZERO,
        GradientDir::Vertical,
        Color::rgb(0xe48b3c),
        Color::rgb(0x8c5120),
    );
    list.frame_rounded(r, Corners::all(6.0), Color::rgb(0xe48b3c), 1.5);
    list.highlight_edge(r, Corners::all(6.0), Color::rgba(116, 144, 164, 89));
    list.with_clip(UiRect::new(30.0, 30.0, 120.0, 40.0), |out| {
        out.with_clip(UiRect::new(35.0, 32.0, 90.0, 30.0), |out| {
            out.styled_text(
                36.0,
                34.0,
                "超长工控面板标题应当按最大宽度优雅省略显示",
                12.5,
                FontStyle::Semibold,
                Some(60.0),
                Color::rgb(0xece7dc),
                Align::Left,
            );
        });
    });
    // 故意追加一个孤立 PopClip，验证渲染层安全兜底不 panic 且不破坏后续绘制。
    list.pop_clip();
    list.polyline(
        vec![[20.0, 100.0], [60.0, 118.0], [120.0, 104.0]],
        Color::rgb(0x35d2e0),
        2.0,
        false,
    );
    list.arc(
        [180.0, 110.0],
        22.0,
        0.0,
        std::f32::consts::PI,
        Color::rgb(0xe8b93c),
        2.0,
    );
    list.sector(
        [240.0, 110.0],
        10.0,
        24.0,
        0.0,
        std::f32::consts::FRAC_PI_2,
        Color::rgb(0x5ac278),
    );
    list.sector(
        [290.0, 110.0],
        0.0,
        20.0,
        0.0,
        std::f32::consts::FRAC_PI_2,
        Color::rgb(0x4aa3e8),
    );
    let icons = [
        IconKind::Close,
        IconKind::Search,
        IconKind::Lock,
        IconKind::Unlock,
        IconKind::Gear,
        IconKind::Power,
        IconKind::Logistics,
        IconKind::Fluid,
        IconKind::Process,
        IconKind::Vault,
        IconKind::Warn,
        IconKind::Success,
        IconKind::Info,
        IconKind::ArrowUp,
        IconKind::ArrowDown,
        IconKind::ArrowLeft,
        IconKind::ArrowRight,
        IconKind::Star,
        IconKind::Copy,
        IconKind::Plus,
        IconKind::Minus,
        IconKind::Check,
        IconKind::Menu,
        IconKind::Refresh,
    ];
    for (i, kind) in icons.into_iter().enumerate() {
        let x = 20.0 + (i % 8) as f32 * 22.0;
        let y = 150.0 + (i / 8) as f32 * 22.0;
        list.icon(UiRect::new(x, y, 16.0, 16.0), kind, Color::rgb(0xece7dc));
    }
    list
}

#[test]
fn all_new_primitives_tessellate_to_pure_mesh_without_callbacks() {
    let ctx = egui::Context::default();
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        ..Default::default()
    };
    let list = build_all_primitives_list();
    let out = ctx.run_ui(raw, |root| {
        paint(
            &root.ctx().layer_painter(layer()),
            &list,
            1.5,
            Vec2::ZERO,
            &FlatIcons,
        );
    });
    let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
    assert!(!primitives.is_empty(), "应产出标准三角网格图元");
    for clipped in &primitives {
        assert!(
            matches!(clipped.primitive, Primitive::Mesh(_)),
            "禁止发出 Primitive::Callback，必须 100% 走 Primitive::Mesh"
        );
    }
}

#[test]
fn paint_cache_preserves_nested_clips_and_invalidates_on_skin_hot_swap() {
    let ctx = egui::Context::default();
    let default = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    ));
    let pack_a = temp_dir("rev-a");
    let pack_b = temp_dir("rev-b");
    fs::write(
        pack_a.join("gui.json"),
        r##"{"colors":{"accent":"#33ccff"}}"##,
    )
    .unwrap();
    fs::write(
        pack_b.join("gui.json"),
        r##"{"colors":{"accent":"#ff55aa"}}"##,
    )
    .unwrap();

    let skin_a = GuiSkin::load(&ctx, &[default.clone(), pack_a.clone()], Some(&default));
    let skin_b = GuiSkin::load(&ctx, &[default.clone(), pack_b.clone()], Some(&default));
    assert!(skin_a.revision() > 0);
    assert!(
        skin_b.revision() > skin_a.revision(),
        "热切换不同自定义材质包时 revision 必须严格单调递增"
    );

    let mut cache = PaintCache::default();
    let mut run_cached = |skin: &GuiSkin, look: Look| {
        let mut list = build_all_primitives_list();
        list.set_look(look);
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
            ..Default::default()
        };
        ctx.run_ui(raw, |root| {
            cache.paint_with_skin(
                &root.ctx().layer_painter(layer()),
                &mut list,
                1.0,
                Vec2::ZERO,
                &FlatIcons,
                Some(skin),
            );
        })
        .shapes
    };

    let s1 = run_cached(&skin_a, Look::Dark);
    let s2 = run_cached(&skin_a, Look::Dark);
    assert_eq!(s1, s2, "静止帧缓存命中应保留完全一致的图形与裁切矩形");
    let s3 = run_cached(&skin_b, Look::Dark);
    assert!(!s3.is_empty());

    let _ = fs::remove_dir_all(&pack_a);
    let _ = fs::remove_dir_all(&pack_b);
}

#[test]
fn egui_text_measure_caches_widths_and_keeps_mono_digits_aligned() {
    let ctx = egui::Context::default();
    let measure = EguiTextMeasure::new(ctx.clone());
    // 首帧前自动回落至 FallbackMeasure，不触发 egui 未初始化字体 panic。
    assert!(measure.width("abc", FontStyle::Regular, 12.5) > 0.0);
    let _ = ctx.run_ui(Default::default(), |_| {
        let w1 = measure.width("111.1", FontStyle::MonoNumeric, 12.5);
        let w8 = measure.width("888.8", FontStyle::MonoNumeric, 12.5);
        assert!(w1 > 0.0);
        assert!(
            (w1 - w8).abs() < 0.01,
            "MonoNumeric 等宽数字宽度应一致: {w1} vs {w8}"
        );
        let cached_before = measure.cached_len();
        assert_eq!(measure.width("111.1", FontStyle::MonoNumeric, 12.5), w1);
        assert_eq!(measure.cached_len(), cached_before, "重复查询应命中缓存");
        let cut = measure.ellipsize("12345678901234567890", FontStyle::Regular, 12.5, 45.0);
        assert!(cut.ends_with('…'));
        assert!(measure.width(&cut, FontStyle::Regular, 12.5) <= 45.0 + 0.5);
    });
}
