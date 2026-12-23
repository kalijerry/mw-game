//! 聊天栏宽度限制、自动换行、4 行滚动窗口与光标定位的单元测试。

use super::chat_layout::{
    caret_segment, chat_width, input_wrap_width, layout_input, message_alpha, message_wrap_width,
    select_open_message_count, visible_row_window, wrap_job, CHAT_MAX_INPUT_LINES, CHAT_MAX_WIDTH,
    INPUT_FONT_SIZE, INPUT_MIN_HEIGHT,
};
use egui::{Color32, FontId, LayerId, Order, Pos2, Rect};

fn with_painter(screen_w: f32, screen_h: f32, mut f: impl FnMut(&egui::Painter)) {
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            Pos2::ZERO,
            egui::vec2(screen_w, screen_h),
        )),
        ..Default::default()
    };
    let _ = ctx.run_ui(raw, |root| {
        let p = root
            .ctx()
            .layer_painter(LayerId::new(Order::Foreground, "chat-test".into()));
        f(&p);
    });
}

#[test]
fn chat_width_clamps_to_screen_margin_and_cap() {
    assert_eq!(chat_width(1920.), CHAT_MAX_WIDTH);
    assert_eq!(chat_width(624.), CHAT_MAX_WIDTH);
    assert_eq!(chat_width(600.), 576.);
    assert_eq!(chat_width(320.), 296.);
    assert_eq!(chat_width(24.), 0.);
    assert_eq!(chat_width(10.), 0.);
}

#[test]
fn visible_row_window_always_contains_cursor_and_caps_at_four() {
    assert_eq!(visible_row_window(0, 0, 4), 0..0);
    assert_eq!(visible_row_window(1, 0, 4), 0..1);
    assert_eq!(visible_row_window(3, 1, 4), 0..3);
    assert_eq!(visible_row_window(4, 0, 4), 0..4);
    assert_eq!(visible_row_window(4, 3, 4), 0..4);

    assert_eq!(visible_row_window(7, 0, 4), 0..4);
    assert_eq!(visible_row_window(7, 3, 4), 0..4);
    assert_eq!(visible_row_window(7, 4, 4), 1..5);
    assert_eq!(visible_row_window(7, 6, 4), 3..7);
    assert_eq!(visible_row_window(7, 99, 4), 3..7);
}

#[test]
fn select_open_message_count_respects_visual_rows_and_height() {
    // 15 条单行消息：受 14 个视觉行上限约束。
    let ones = vec![1; 15];
    let hs = vec![20.; 15];
    assert_eq!(select_open_message_count(&ones, &hs, 14, 1000., 3.), 14);

    // 5 条各 3 行消息：第 5 条会让总视觉行到 15，只保留 4 条（12 行）。
    let threes = vec![3; 5];
    let hs3 = vec![60.; 5];
    assert_eq!(select_open_message_count(&threes, &hs3, 14, 1000., 3.), 4);

    // 高度不足：3 条各 60px + 间距 3px，125px 只能放下 2 条（123px）。
    assert_eq!(
        select_open_message_count(&[1, 1, 1], &[60., 60., 60.], 14, 125., 3.),
        2
    );

    // 最新一条本身超高时仍保留 1 条交由绘制裁剪到顶部。
    assert_eq!(
        select_open_message_count(&[18, 1], &[400., 20.], 14, 100., 3.),
        1
    );

    // 无可用高度时不显示。
    assert_eq!(select_open_message_count(&[1], &[20.], 14, 0., 3.), 0);
}

#[test]
fn message_alpha_is_shared_per_message_and_clamped() {
    assert_eq!(message_alpha(true, 100., 0., 9.), 1.);
    assert_eq!(message_alpha(false, 2., 0., 9.), 1.);
    let mid = message_alpha(false, 8.25, 0., 9.);
    assert!((mid - 0.5).abs() < 1e-4);
    assert_eq!(message_alpha(false, 9., 0., 9.), 0.);
    assert_eq!(message_alpha(false, 12., 0., 9.), 0.);
}

#[test]
fn long_english_and_command_input_wrap_and_scroll_with_cursor() {
    with_painter(1280., 720., |p| {
        let font = FontId::proportional(INPUT_FONT_SIZE);
        let width = chat_width(1280.);

        // 空输入保持最小高度和 1 行窗口。
        let empty = layout_input(p, "", 0, width, font.clone());
        assert!(empty.box_height >= INPUT_MIN_HEIGHT);
        assert!(empty.visible_rows.len() <= 1);

        // 短输入 1 行。
        let short = layout_input(p, "hello", 5, width, font.clone());
        assert_eq!(short.galley.rows.len(), 1);
        assert_eq!(short.visible_rows, 0..1);

        // 长英文句子按词换行并超过 4 行。
        let long = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega ".repeat(3);
        let char_len = long.chars().count();
        let at_end = layout_input(p, &long, char_len, width, font.clone());
        assert!(
            at_end.galley.rows.len() > CHAT_MAX_INPUT_LINES,
            "rows={}",
            at_end.galley.rows.len()
        );
        assert_eq!(at_end.visible_rows.len(), CHAT_MAX_INPUT_LINES);
        assert!(at_end.visible_rows.contains(&at_end.cursor_row));
        assert!(at_end.scroll_y > 0.);
        assert!(at_end.box_height > short.box_height * 2.);

        // 4 行上限：再长的文本框高也不超过 4 行。
        let longer = format!("{long}{long}");
        let capped = layout_input(p, &longer, longer.chars().count(), width, font.clone());
        assert!(
            (capped.box_height - at_end.box_height).abs() <= 2.,
            "capped={} at_end={}",
            capped.box_height,
            at_end.box_height
        );

        // 光标移回开头时，滚动窗口回到 0..4 且光标线段在输入框内。
        let at_start = layout_input(p, &long, 0, width, font.clone());
        assert_eq!(at_start.visible_rows, 0..CHAT_MAX_INPUT_LINES);
        assert_eq!(at_start.cursor_row, 0);
        assert_eq!(at_start.scroll_y, 0.);
        let rect =
            Rect::from_min_size(Pos2::new(12., 500.), egui::vec2(width, at_start.box_height));
        let seg_start = caret_segment(&at_start, 0, char_len, rect);
        let seg_end = caret_segment(&at_end, char_len, char_len, rect);
        for seg in [seg_start, seg_end] {
            assert!(seg[0].x >= rect.left() && seg[0].x <= rect.right());
            assert!(seg[0].y >= rect.top() && seg[1].y <= rect.bottom());
            assert!(seg[1].y > seg[0].y);
        }
        assert!(
            seg_end[0].y > seg_start[0].y,
            "end caret should sit on lower row than start caret: {seg_start:?} vs {seg_end:?}"
        );

        // 消息换行：超宽长英文在窄屏下严格拆成多行且不超过目标宽度。
        let narrow = chat_width(360.);
        let wrap_w = message_wrap_width(narrow);
        let msg = wrap_job(
            long.clone(),
            FontId::proportional(15.),
            Color32::WHITE,
            wrap_w,
        );
        let galley = p.layout_job(msg);
        assert!(galley.rows.len() > 2);
        assert!(galley.size().x <= wrap_w + 1.);

        // 长无空格命令与长中文同样按聊天区宽度拆成多行。
        let long_cmd = format!("/give @s {}", "stone_brick_wall_".repeat(12));
        let cmd_layout = layout_input(p, &long_cmd, long_cmd.chars().count(), narrow, font.clone());
        assert!(cmd_layout.galley.rows.len() > 2);
        assert!(cmd_layout.galley.size().x <= input_wrap_width(narrow) + 1.);

        let long_zh = "这是一段用于验证聊天栏按字符自动换行的很长中文测试文本".repeat(6);
        let zh_galley = p.layout_job(wrap_job(
            long_zh,
            FontId::proportional(15.),
            Color32::WHITE,
            wrap_w,
        ));
        assert!(zh_galley.rows.len() > 2);
        assert!(zh_galley.size().x <= wrap_w + 1.);

        // 输入框换行宽度始终小于等于外框宽度。
        assert!(input_wrap_width(narrow) < narrow);
        assert!(message_wrap_width(narrow) < narrow);
    });
}
