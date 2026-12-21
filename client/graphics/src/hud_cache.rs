//! 界面网格的跨帧沿用：图形逐个相同就继续用上一帧的三角网格，也不再上传。
//!
//! 比较只求便宜和稳妥：文字按“是不是同一份排版”判断，认不出来就当作变了。网格先看是不是同一份，
//! 不是再逐点比，因为每张图片（如小地图）每帧都会新建一个四顶点网格。
use egui::epaint::{ClippedPrimitive, ClippedShape, TessellationOptions};
use egui::Shape;
use std::sync::Arc;

/// 图形之外影响网格与上传内容的条件。
#[derive(Clone, Copy, PartialEq)]
struct Setup {
    pixels_per_point: f32,
    size: [u32; 2],
    /// 字体图集长大后，字形的归一化坐标会变。
    atlas: [usize; 2],
    options: TessellationOptions,
}

/// 上一帧的图形和由它们得到的网格。
#[derive(Default)]
pub(crate) struct HudCache {
    setup: Option<Setup>,
    shapes: Vec<ClippedShape>,
    pub paint: Vec<ClippedPrimitive>,
}

impl HudCache {
    /// 换上本帧的图形。返回 `true` 表示 `paint` 已重做，需要重新上传。
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        shapes: Vec<ClippedShape>,
        pixels_per_point: f32,
        size: [u32; 2],
    ) -> bool {
        let setup = Setup {
            pixels_per_point,
            size,
            atlas: ctx.fonts(|f| f.font_image_size()),
            options: ctx.tessellation_options(|o| *o),
        };
        if self.setup == Some(setup) && same_list(&self.shapes, &shapes) {
            return false;
        }
        self.setup = Some(setup);
        self.shapes.clone_from(&shapes);
        self.paint = ctx.tessellate(shapes, pixels_per_point);
        true
    }
}

fn same_list(a: &[ClippedShape], b: &[ClippedShape]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.clip_rect == b.clip_rect && same(&a.shape, &b.shape))
}

fn same(a: &Shape, b: &Shape) -> bool {
    match (a, b) {
        (Shape::Text(a), Shape::Text(b)) => {
            Arc::ptr_eq(&a.galley, &b.galley)
                && a.pos == b.pos
                && a.underline == b.underline
                && a.fallback_color == b.fallback_color
                && a.override_text_color == b.override_text_color
                && a.opacity_factor == b.opacity_factor
                && a.angle == b.angle
        }
        (Shape::Mesh(a), Shape::Mesh(b)) => Arc::ptr_eq(a, b) || a == b,
        (Shape::Vec(a), Shape::Vec(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        // 回调自己往显卡写东西，每帧都要走一遍。
        (Shape::Callback(_), _) => false,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Align2, Color32, FontId, LayerId, Rect};

    struct Rig {
        ctx: egui::Context,
        cache: HudCache,
    }

    impl Rig {
        /// 画一帧；返回网格是否重做，并核对沿用的网格与重新计算的完全相同。
        fn frame(&mut self, ppp: f32, draw: impl Fn(&egui::Painter)) -> bool {
            let mut raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(400., 300.))),
                ..Default::default()
            };
            raw.viewports
                .entry(raw.viewport_id)
                .or_default()
                .native_pixels_per_point = Some(ppp);
            let out = self
                .ctx
                .run_ui(raw, |ui| draw(&ui.ctx().layer_painter(LayerId::debug())));
            let want = self.ctx.tessellate(out.shapes.clone(), ppp);
            let redone = self.cache.update(&self.ctx, out.shapes, ppp, [400, 300]);
            assert_eq!(want.len(), self.cache.paint.len());
            for (a, b) in want.iter().zip(&self.cache.paint) {
                assert_eq!(a.clip_rect, b.clip_rect);
                match (&a.primitive, &b.primitive) {
                    (egui::epaint::Primitive::Mesh(a), egui::epaint::Primitive::Mesh(b)) => {
                        assert_eq!(a, b)
                    }
                    _ => panic!("只画了网格"),
                }
            }
            redone
        }
    }

    fn panel(p: &egui::Painter, text: &str, w: f32) {
        p.rect_filled(
            Rect::from_min_size(pos2(5., 5.), vec2(w, 20.)),
            3.,
            Color32::RED,
        );
        p.circle_filled(pos2(50., 80.), 9., Color32::GREEN);
        let font = FontId::proportional(14.);
        p.text(pos2(10., 40.), Align2::LEFT_TOP, text, font, Color32::WHITE);
    }

    #[test]
    fn identical_frames_reuse_the_mesh_and_any_difference_redoes_it() {
        let mut r = Rig {
            ctx: egui::Context::default(),
            cache: HudCache::default(),
        };
        assert!(r.frame(1., |p| panel(p, "12:00", 60.)));
        r.frame(1., |p| panel(p, "12:00", 60.));
        assert!(!r.frame(1., |p| panel(p, "12:00", 60.)));
        assert!(r.frame(1., |p| panel(p, "12:01", 60.)), "文字变了");
        assert!(r.frame(1., |p| panel(p, "12:01", 61.)), "矩形变了");
        assert!(r.frame(2., |p| panel(p, "12:01", 61.)), "像素密度变了");
        assert!(r.frame(2., |_| {}), "图形没了");
    }

    #[test]
    fn an_image_redrawn_every_frame_still_reuses_the_mesh() {
        let mut r = Rig {
            ctx: egui::Context::default(),
            cache: HudCache::default(),
        };
        let image = |p: &egui::Painter, x: f32| {
            let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
            let at = Rect::from_min_size(pos2(x, 5.), vec2(64., 64.));
            p.image(egui::TextureId::User(7), at, uv, Color32::WHITE);
        };
        assert!(r.frame(1., |p| image(p, 5.)));
        r.frame(1., |p| image(p, 5.));
        assert!(!r.frame(1., |p| image(p, 5.)));
        assert!(r.frame(1., |p| image(p, 6.)), "图片挪了");
    }

    #[test]
    fn a_grown_font_atlas_redoes_unchanged_text() {
        let mut r = Rig {
            ctx: egui::Context::default(),
            cache: HudCache::default(),
        };
        let size = |r: &Rig| r.ctx.fonts(|f| f.font_image_size());
        for _ in 0..3 {
            r.frame(1., |p| panel(p, "abc", 60.));
        }
        let before = size(&r);
        // 只排版不画出来：图形不变，图集却长大。
        let redone = r.frame(1., |p| {
            panel(p, "abc", 60.);
            for px in 40..140 {
                let font = FontId::proportional(px as f32);
                let _ = p.layout_no_wrap("ABCDEFGHWM".into(), font, Color32::WHITE);
            }
        });
        assert_ne!(size(&r), before, "测试要让图集真的长大");
        assert!(redone);
    }
}
