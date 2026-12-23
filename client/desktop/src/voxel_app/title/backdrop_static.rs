//! 低配设备、移动端/窄屏与「减弱动态效果」下的预烘焙静态景深氛围图回退。
//!
//! 100% 走纯 `egui::Mesh` 纹理铺底（零额外 3D 着色器压力），支持柔和微缩放平移并在
//! 「减弱动态效果」开启时完全静止。

use egui::{
    Color32, ColorImage, Context, LayerId, Order, Pos2, Rect, TextureHandle, TextureOptions,
};

const TEX_W: usize = 320;
const TEX_H: usize = 180;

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

        // 柔和微缩放平移；开启「减弱动态效果」时保持完全静止。
        let uv = if reduced_motion {
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0))
        } else {
            let zoom = 0.035 + 0.015 * (seconds * 0.14).sin();
            let pan_x = 0.018 * (seconds * 0.09).cos();
            let pan_y = 0.010 * (seconds * 0.07).sin();
            let u0 = (zoom + pan_x).clamp(0.0, 0.08);
            let v0 = (zoom + pan_y).clamp(0.0, 0.08);
            Rect::from_min_max(
                Pos2::new(u0, v0),
                Pos2::new(1.0 - zoom + pan_x, 1.0 - zoom + pan_y),
            )
        };
        painter.image(tex.id(), screen, uv, Color32::WHITE);
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn mix_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

/// 生成确定性「暮锻」落日海岬与工坊灯火景深氛围图（无纯黑 `#000000` / 纯白 `#FFFFFF`）。
fn build_twilight_image() -> ColorImage {
    let mut pixels = Vec::with_capacity(TEX_W * TEX_H);
    let zenith = [18.0, 29.0, 41.0];
    let mid_sky = [37.0, 52.0, 68.0];
    let horizon = [194.0, 118.0, 64.0];
    let sea_deep = [19.0, 30.0, 40.0];
    let sea_glint = [182.0, 114.0, 60.0];
    let cliff_far = [28.0, 39.0, 48.0];
    let cliff_near = [21.0, 30.0, 38.0];
    let ember = [235.0, 154.0, 74.0];

    for py in 0..TEX_H {
        let v = py as f32 / (TEX_H - 1) as f32;
        for px in 0..TEX_W {
            let u = px as f32 / (TEX_W - 1) as f32;
            let mut rgb = if v < 0.56 {
                let t = v / 0.56;
                if t < 0.55 {
                    mix_rgb(zenith, mid_sky, t / 0.55)
                } else {
                    mix_rgb(mid_sky, horizon, ((t - 0.55) / 0.45).powf(1.5))
                }
            } else {
                let wt = (v - 0.56) / 0.44;
                let base = mix_rgb(horizon, sea_deep, (wt * 1.4).clamp(0.0, 1.0));
                let glint =
                    (1.0 - ((u - 0.67) * 5.2).abs()).clamp(0.0, 1.0).powf(2.2) * (1.0 - wt * 0.65);
                mix_rgb(base, sea_glint, glint * 0.55)
            };

            // 太阳暮色光晕（偏右释放左侧导航栏）。
            let sd = ((u - 0.68).powi(2) * 1.8 + (v - 0.50).powi(2) * 3.2).sqrt();
            let sun = (1.0 - sd * 2.2).clamp(0.0, 1.0).powf(2.4);
            rgb = mix_rgb(rgb, ember, sun * 0.62);

            // 远景山脊与近景海岬工坊剪影。
            let far_ridge = 0.54 - 0.08 * (u * 5.4 + 0.6).sin().abs() - 0.04 * (u * 11.0).cos();
            if v > far_ridge && v < 0.64 {
                rgb = mix_rgb(rgb, cliff_far, 0.72);
            }
            let headland = 0.64 - 0.14 * (1.0 - ((u - 0.64) * 3.2).abs()).clamp(0.0, 1.0);
            if v > headland {
                rgb = mix_rgb(rgb, cliff_near, 0.88);
            }
            // 工坊灯塔柔焦暖光点（模拟浅景深散景）。
            let beacon_d = ((u - 0.64).powi(2) * 2.4 + (v - 0.49).powi(2) * 4.2).sqrt();
            let bokeh = (1.0 - beacon_d * 9.5).clamp(0.0, 1.0).powf(1.8);
            rgb = mix_rgb(rgb, ember, bokeh * 0.85);

            // 柔和四角暗角。
            let vx = (u - 0.5) * 2.0;
            let vy = (v - 0.5) * 2.0;
            let vig = (1.0 - (vx * vx + vy * vy) * 0.24).clamp(0.58, 1.0);
            pixels.push(Color32::from_rgb(
                (rgb[0] * vig).round().clamp(10.0, 245.0) as u8,
                (rgb[1] * vig).round().clamp(14.0, 245.0) as u8,
                (rgb[2] * vig).round().clamp(18.0, 245.0) as u8,
            ));
        }
    }
    ColorImage::new([TEX_W, TEX_H], pixels)
}
