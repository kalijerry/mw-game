//! 低配设备、移动端/窄屏与「减弱动态效果」下的预烘焙静态景深氛围图回退。
//!
//! 100% 走纯 `egui::Mesh` 纹理铺底（零额外 3D 着色器压力），桌面端按高清画幅生成并
//! 对山脊/海岬轮廓做斜率感知抗锯齿与等比裁切（避免 320×180 拉伸发糊与阶梯锯齿），
//! 支持柔和微缩放平移并在「减弱动态效果」开启时完全静止。

use egui::{
    Color32, ColorImage, Context, LayerId, Order, Pos2, Rect, TextureHandle, TextureOptions,
};

#[cfg(target_os = "android")]
const TEX_W: usize = 960;
#[cfg(target_os = "android")]
const TEX_H: usize = 540;
#[cfg(not(target_os = "android"))]
const TEX_W: usize = 1920;
#[cfg(not(target_os = "android"))]
const TEX_H: usize = 1080;

/// 轮廓法向抗锯齿半宽（纹理像素）。
const EDGE_AA_HALF_PX: f32 = 0.55;
/// 远景山脊下边界与近景海岬衔接处的纵坐标。
const FAR_RIDGE_BOTTOM_V: f32 = 0.64;

/// 预计算单列山脊/海岬轮廓位置与法向缩放系数（将垂直像素差换算为轮廓法向像素距）。
#[derive(Clone, Copy)]
struct RidgeColumn {
    v: f32,
    inv_normal: f32,
}

/// 缓存静态景深氛围图句柄，按需生成一次并跨帧零上传复用。
#[derive(Default)]
pub(super) struct StaticBackdrop {
    handle: Option<TextureHandle>,
}

impl StaticBackdrop {
    /// 将预烘焙暮色海岬景深氛围图绘制到背景图层（纯 `egui::Mesh`）。
    pub(super) fn paint(&mut self, ctx: &Context, seconds: f32, reduced_motion: bool) {
        let tex = self.handle.get_or_insert_with(|| {
            let image = build_twilight_image();
            ctx.load_texture("mw-title-static-backdrop", image, TextureOptions::LINEAR)
        });
        let screen = ctx.content_rect();
        let layer = LayerId::new(Order::Background, egui::Id::new("mw-title-static-bg"));
        let painter = ctx.layer_painter(layer);
        let uv = cover_uv(
            (screen.width(), screen.height()),
            (TEX_W as f32, TEX_H as f32),
            seconds,
            reduced_motion,
        );
        painter.image(tex.id(), screen, uv, Color32::WHITE);
    }
}

/// 计算等比铺满（cover）且严格落于 `[0, 1]` 内的 UV 矩形；减动效时保持静止。
fn cover_uv(
    screen_size: (f32, f32),
    tex_size: (f32, f32),
    seconds: f32,
    reduced_motion: bool,
) -> Rect {
    let (sw, sh) = screen_size;
    let (tw, th) = tex_size;
    let (base_u, base_v) = if sw.is_finite() && sh.is_finite() && sw > 0.0 && sh > 0.0 && th > 0.0 {
        let screen_aspect = sw / sh;
        let tex_aspect = tw / th;
        if screen_aspect > tex_aspect {
            (1.0, (tex_aspect / screen_aspect).clamp(0.25, 1.0))
        } else {
            ((screen_aspect / tex_aspect).clamp(0.25, 1.0), 1.0)
        }
    } else {
        (1.0, 1.0)
    };
    if reduced_motion {
        let u0 = 0.5 - base_u * 0.5;
        let v0 = 0.5 - base_v * 0.5;
        return Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u0 + base_u, v0 + base_v));
    }
    let zoom = 0.035 + 0.015 * (seconds * 0.14).sin();
    let span_u = base_u * (1.0 - 2.0 * zoom);
    let span_v = base_v * (1.0 - 2.0 * zoom);
    let max_pan_x = (0.5 - span_u * 0.5).clamp(0.0, 0.018);
    let max_pan_y = (0.5 - span_v * 0.5).clamp(0.0, 0.010);
    let pan_x = max_pan_x * (seconds * 0.09).cos();
    let pan_y = max_pan_y * (seconds * 0.07).sin();
    let u0 = (0.5 - span_u * 0.5 + pan_x).clamp(0.0, 1.0 - span_u);
    let v0 = (0.5 - span_v * 0.5 + pan_y).clamp(0.0, 1.0 - span_v);
    Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u0 + span_u, v0 + span_v))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

fn far_ridge_v(u: f32) -> f32 {
    0.54 - 0.08 * (u * 5.4 + 0.6).sin().abs() - 0.04 * (u * 11.0).cos()
}

fn headland_v(u: f32) -> f32 {
    0.64 - 0.14 * (1.0 - ((u - 0.64) * 3.2).abs()).clamp(0.0, 1.0)
}

fn sample_column(u: f32, w: usize, h: usize, curve: impl Fn(f32) -> f32) -> RidgeColumn {
    let inv_w = 1.0 / (w.saturating_sub(1).max(1)) as f32;
    let h_span = (h.saturating_sub(1).max(1)) as f32;
    let du = inv_w * 0.5;
    let slope_uv = (curve(u + du) - curve(u - du)) / (2.0 * du);
    let slope_px = slope_uv * (h_span * inv_w);
    RidgeColumn {
        v: curve(u),
        inv_normal: 1.0 / (1.0 + slope_px * slope_px).sqrt(),
    }
}

fn coverage_below(v: f32, col: RidgeColumn, h_span: f32) -> f32 {
    let perp_px = (v - col.v) * h_span * col.inv_normal;
    smoothstep(-EDGE_AA_HALF_PX, EDGE_AA_HALF_PX, perp_px)
}

/// 生成确定性「暮锻」落日海岬与工坊灯火景深氛围图（无纯黑 `#000000` / 纯白 `#FFFFFF`）。
fn build_twilight_image() -> ColorImage {
    build_twilight_image_sized(TEX_W, TEX_H)
}

fn build_twilight_image_sized(w: usize, h: usize) -> ColorImage {
    let mut pixels = Vec::with_capacity(w * h);
    let w_span = (w.saturating_sub(1).max(1)) as f32;
    let h_span = (h.saturating_sub(1).max(1)) as f32;
    let inv_w = 1.0 / w_span;
    let inv_h = 1.0 / h_span;

    let mut far_cols = Vec::with_capacity(w);
    let mut head_cols = Vec::with_capacity(w);
    for px in 0..w {
        let u = px as f32 * inv_w;
        far_cols.push(sample_column(u, w, h, far_ridge_v));
        head_cols.push(sample_column(u, w, h, headland_v));
    }

    let zenith = [18.0, 29.0, 41.0];
    let mid_sky = [37.0, 52.0, 68.0];
    let horizon = [194.0, 118.0, 64.0];
    let sea_deep = [19.0, 30.0, 40.0];
    let sea_glint = [182.0, 114.0, 60.0];
    let cliff_far = [28.0, 39.0, 48.0];
    let cliff_near = [21.0, 30.0, 38.0];
    let ember = [235.0, 154.0, 74.0];

    for py in 0..h {
        let v = py as f32 * inv_h;
        let sky_rgb = if v < 0.56 {
            let t = v / 0.56;
            if t < 0.55 {
                mix_rgb(zenith, mid_sky, t / 0.55)
            } else {
                mix_rgb(mid_sky, horizon, ((t - 0.55) / 0.45).powf(1.5))
            }
        } else {
            horizon
        };
        let wt = ((v - 0.56) / 0.44).clamp(0.0, 1.0);
        let sea_base = mix_rgb(horizon, sea_deep, (wt * 1.4).clamp(0.0, 1.0));
        let sea_glint_fade = (1.0 - wt * 0.65) * 0.55;
        let far_bottom = 1.0
            - smoothstep(
                -EDGE_AA_HALF_PX,
                EDGE_AA_HALF_PX,
                (v - FAR_RIDGE_BOTTOM_V) * h_span,
            );
        let vy = (v - 0.5) * 2.0;
        let sun_v_term = (v - 0.50).powi(2) * 3.2;
        let beacon_v_term = (v - 0.49).powi(2) * 4.2;

        for px in 0..w {
            let u = px as f32 * inv_w;
            let mut rgb = if v < 0.56 {
                sky_rgb
            } else {
                let glint = (1.0 - ((u - 0.67) * 5.2).abs()).clamp(0.0, 1.0).powf(2.2);
                mix_rgb(sea_base, sea_glint, glint * sea_glint_fade)
            };

            // 太阳暮色光晕（偏右释放左侧导航栏）。
            let sd = ((u - 0.68).powi(2) * 1.8 + sun_v_term).sqrt();
            if sd < 1.0 / 2.2 {
                let sun = (1.0 - sd * 2.2).powf(2.4);
                rgb = mix_rgb(rgb, ember, sun * 0.62);
            }

            // 远景山脊与近景海岬工坊剪影（斜率感知法向抗锯齿）。
            if far_bottom > 0.0 {
                let far_cov = coverage_below(v, far_cols[px], h_span) * far_bottom;
                if far_cov > 0.0 {
                    rgb = mix_rgb(rgb, cliff_far, 0.72 * far_cov);
                }
            }
            let head_cov = coverage_below(v, head_cols[px], h_span);
            if head_cov > 0.0 {
                rgb = mix_rgb(rgb, cliff_near, 0.88 * head_cov);
            }

            // 工坊灯塔柔焦暖光点（模拟浅景深散景）。
            let beacon_d = ((u - 0.64).powi(2) * 2.4 + beacon_v_term).sqrt();
            if beacon_d < 1.0 / 9.5 {
                let bokeh = (1.0 - beacon_d * 9.5).powf(1.8);
                rgb = mix_rgb(rgb, ember, bokeh * 0.85);
            }

            // 柔和四角暗角。
            let vx = (u - 0.5) * 2.0;
            let vig = (1.0 - (vx * vx + vy * vy) * 0.24).clamp(0.58, 1.0);
            pixels.push(Color32::from_rgb(
                (rgb[0] * vig).round().clamp(10.0, 245.0) as u8,
                (rgb[1] * vig).round().clamp(14.0, 245.0) as u8,
                (rgb[2] * vig).round().clamp(18.0, 245.0) as u8,
            ));
        }
    }
    ColorImage::new([w, h], pixels)
}

#[cfg(test)]
mod tests;
