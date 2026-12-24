use super::*;

fn luminance(c: Color32) -> f32 {
    c.r() as f32 * 0.299 + c.g() as f32 * 0.587 + c.b() as f32 * 0.114
}

#[test]
fn desktop_backdrop_uses_high_resolution_without_hard_ridge_steps() {
    const { assert!(TEX_W >= 960 && TEX_H >= 540) };
    let img = build_twilight_image_sized(1280, 720);
    assert_eq!(img.size, [1280, 720]);

    // 在右侧远山斜坡（u ≈ 0.78）采样，相邻行之间应有平滑的抗锯齿过渡像素。
    let px = (0.78_f32 * 1279.0).round() as usize;
    let u = px as f32 / 1279.0;
    let ridge_y = (far_ridge_v(u) * 719.0).round() as usize;
    let lum_above = luminance(img[(px, ridge_y.saturating_sub(3))]);
    let lum_below = luminance(img[(px, (ridge_y + 3).min(719))]);
    assert!(lum_above > lum_below + 8.0, "远山轮廓两侧应有清晰明暗对比");
    let has_aa = (ridge_y.saturating_sub(2)..=(ridge_y + 2).min(719)).any(|y| {
        let l = luminance(img[(px, y)]);
        l < lum_above - 2.0 && l > lum_below + 2.0
    });
    assert!(has_aa, "远山斜坡轮廓应存在抗锯齿过渡像素");
}

#[test]
fn ridge_color_transition_stays_tight_and_free_of_wide_blur() {
    let img = build_twilight_image_sized(1920, 1080);
    // 在右侧远山陡坡段检查抗锯齿过渡宽度不超过数像素（无糊边）。
    let px = (0.80_f32 * 1919.0).round() as usize;
    let u = px as f32 / 1919.0;
    let ridge_y = (far_ridge_v(u) * 1079.0).round() as usize;
    let top = luminance(img[(px, ridge_y.saturating_sub(6))]);
    let bot = luminance(img[(px, (ridge_y + 6).min(1079))]);
    let lo = top.min(bot) + (top - bot).abs() * 0.1;
    let hi = top.max(bot) - (top - bot).abs() * 0.1;
    let transition_rows = (ridge_y.saturating_sub(6)..=(ridge_y + 6).min(1079))
        .filter(|&y| {
            let l = luminance(img[(px, y)]);
            l > lo && l < hi
        })
        .count();
    assert!(
        (1..=4).contains(&transition_rows),
        "远山边缘过渡带宽应锐利且含抗锯齿（当前 {transition_rows} 行）"
    );
}

#[test]
fn headland_slope_has_consistent_antialiasing() {
    let img = build_twilight_image_sized(1280, 720);
    let px = (0.76_f32 * 1279.0).round() as usize;
    let u = px as f32 / 1279.0;
    let head_y = (headland_v(u) * 719.0).round() as usize;
    let top = luminance(img[(px, head_y.saturating_sub(5))]);
    let bot = luminance(img[(px, (head_y + 5).min(719))]);
    assert!(top > bot + 2.0, "海岬斜坡两侧应有清晰对比");
    let has_mid = (head_y.saturating_sub(2)..=(head_y + 2).min(719)).any(|y| {
        let l = luminance(img[(px, y)]);
        l > bot + 0.5 && l < top - 0.5
    });
    assert!(has_mid, "海岬斜坡轮廓应存在抗锯齿过渡像素");
}

#[test]
fn cover_uv_preserves_aspect_bounds_and_static_reduced_motion() {
    for screen in [
        (2560.0, 1600.0),
        (1920.0, 1080.0),
        (3440.0, 1440.0),
        (800.0, 1200.0),
    ] {
        let uv = cover_uv(screen, (1920.0, 1080.0), 12.5, false);
        assert!(uv.min.x >= 0.0 && uv.min.y >= 0.0);
        assert!(uv.max.x <= 1.0 && uv.max.y <= 1.0);
        assert!(uv.width() > 0.0 && uv.height() > 0.0);
        let uv_aspect = (uv.width() * 1920.0) / (uv.height() * 1080.0);
        let want = (screen.0 / screen.1).clamp(1920.0 / 1080.0 * 0.25, 1920.0 / 1080.0 * 4.0);
        assert!(
            (uv_aspect - want).abs() < 1e-3,
            "screen={screen:?} aspect mismatch"
        );
    }
    let a = cover_uv((2560.0, 1600.0), (1920.0, 1080.0), 0.0, true);
    let b = cover_uv((2560.0, 1600.0), (1920.0, 1080.0), 99.0, true);
    assert_eq!(a, b);
}

#[test]
fn left_panel_region_brightness_stays_unchanged_from_original_formula() {
    let img = build_twilight_image_sized(1280, 720);
    // 左侧菜单覆盖区域（u ∈ [0.05, 0.25]）保持深邃暮色底，确保文字对比度不被改变。
    let mut sum = 0.0_f64;
    let mut count = 0_usize;
    for py in (180..540).step_by(20) {
        for px in (64..320).step_by(16) {
            sum += luminance(img[(px, py)]) as f64;
            count += 1;
        }
    }
    let avg = sum / count as f64;
    assert!(
        avg < 65.0,
        "左侧菜单背景平均亮度应保持深色调以维持对比度（当前 {avg:.1}）"
    );
}
