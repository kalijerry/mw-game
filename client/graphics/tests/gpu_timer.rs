//! 离屏渲染下验证 GPU 时间戳查询能返回有效的正耗时（而非 Metal 同缓冲解析时的 0.00ms）。
//! 没有可用离屏设备或不支持时间戳查询时自动跳过。

use mw_graphics::Renderer;
use mw_scene::scene::{Cube, Frame};

fn draw_frame(r: &mut Renderer, seconds: f32) {
    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(256., 256.));
    let input = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |_| {});
    let cube = Cube {
        center: [0., 0., -5.],
        size: [2.; 3],
        color: 0xe9954e,
        glow: 0.,
    };
    let frame = Frame {
        eye: glam::DVec3::ZERO,
        forward: glam::Vec3::NEG_Z,
        up: glam::Vec3::Y,
        seconds,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[cube],
        fov: 60.,
        far: 200.,
    };
    r.draw(&frame, &ctx, output, None).expect("绘制");
}

#[test]
fn offscreen_gpu_timer_reports_positive_frame_time() {
    let Ok(mut r) = Renderer::offscreen([256, 256], false) else {
        return;
    };
    let supported = r
        .gpu_report()
        .details
        .iter()
        .any(|(k, v)| k == "gpu_timestamps" && v == "true");
    if !supported {
        return;
    }
    r.keep_offscreen_target();
    for i in 0..8 {
        draw_frame(&mut r, i as f32 * 0.016);
        r.wait_idle().expect("等待显卡完成");
    }
    let ms = r.gpu_ms();
    eprintln!("offscreen wait_idle gpu_ms = {ms:?}");
    assert!(
        ms.is_some_and(|v| v.is_finite() && v > 0.0),
        "预期正的 GPU 帧耗时，实际为 {ms:?}"
    );

    // 连续提交（不逐帧 wait_idle）也应能通过延后槽位回读到正耗时。
    for i in 8..24 {
        draw_frame(&mut r, i as f32 * 0.016);
    }
    r.wait_idle().expect("等待显卡完成");
    let pipelined = r.gpu_ms();
    eprintln!("offscreen pipelined gpu_ms = {pipelined:?}");
    assert!(
        pipelined.is_some_and(|v| v.is_finite() && v > 0.0),
        "预期连续提交后仍返回正的 GPU 帧耗时，实际为 {pipelined:?}"
    );
}
