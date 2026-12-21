//! 界面网格的跨帧沿用：图形按固定个数分段，整段相同就继续用上一帧的三角网格；
//! 每一段都相同时连上传也省掉。
//!
//! 比较只求便宜和稳妥：文字按“是不是同一份排版”判断，认不出来就当作变了。网格先看是不是同一份，
//! 不是再逐点比，因为每张图片（如小地图）每帧都会新建一个四顶点网格。
use egui::epaint::{ClippedPrimitive, ClippedShape, TessellationOptions};
use egui::Shape;
use std::sync::Arc;

/// 一段的图形个数。小了每段的固定开销占比高，大了一个数字变化就连累更多图形。
const SEGMENT: usize = 32;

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
    /// 每段在 `paint` 里占几个网格。
    counts: Vec<usize>,
    pub paint: Vec<ClippedPrimitive>,
}

impl HudCache {
    /// 换上本帧的图形。返回 `true` 表示 `paint` 有变化，需要重新上传。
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
        if self.setup != Some(setup) {
            // 旧网格全部作废。
            self.shapes.clear();
            self.counts.clear();
            self.paint.clear();
        }
        self.setup = Some(setup);
        let segments = shapes.len().div_ceil(SEGMENT);
        let kept = |i: usize, new: &[ClippedShape]| {
            let old = self.shapes.chunks(SEGMENT).nth(i);
            old.is_some_and(|old| same_list(old, new))
        };
        let kept: Vec<bool> = shapes
            .chunks(SEGMENT)
            .enumerate()
            .map(|(i, new)| kept(i, new))
            .collect();
        if segments == self.counts.len() && kept.iter().all(|k| *k) {
            return false;
        }
        let mut old = std::mem::take(&mut self.paint).into_iter();
        let old_counts = std::mem::take(&mut self.counts);
        for (i, new) in shapes.chunks(SEGMENT).enumerate() {
            let before = self.paint.len();
            let reused = old.by_ref().take(old_counts.get(i).copied().unwrap_or(0));
            if kept[i] {
                self.paint.extend(reused);
            } else {
                reused.for_each(drop);
                self.paint
                    .extend(ctx.tessellate(new.to_vec(), pixels_per_point));
            }
            self.counts.push(self.paint.len() - before);
        }
        self.shapes = shapes;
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
            assert_eq!(merged(&want), merged(&self.cache.paint));
            redone
        }
    }

    /// 分段会在段边界多切一刀。把裁剪框和贴图相同的相邻网格接起来，才好和一次算完的比。
    fn merged(list: &[ClippedPrimitive]) -> Vec<(Rect, egui::Mesh)> {
        let mut out: Vec<(Rect, egui::Mesh)> = Vec::new();
        for p in list {
            let egui::epaint::Primitive::Mesh(mesh) = &p.primitive else {
                panic!("只画了网格");
            };
            match out.last_mut() {
                Some((clip, last))
                    if *clip == p.clip_rect && last.texture_id == mesh.texture_id =>
                {
                    last.append_ref(mesh)
                }
                _ => out.push((p.clip_rect, mesh.clone())),
            }
        }
        out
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
    fn a_change_in_one_segment_keeps_the_meshes_of_the_others() {
        let mut r = Rig {
            ctx: egui::Context::default(),
            cache: HudCache::default(),
        };
        let row = |p: &egui::Painter, n: usize, moved: usize| {
            for i in 0..n {
                let y = if i == moved { 9. } else { 5. };
                let at = Rect::from_min_size(pos2(i as f32 * 3., y), vec2(2., 2.));
                p.rect_filled(at, 0., Color32::RED);
            }
        };
        let n = SEGMENT * 3;
        let address = |r: &Rig, i: usize| match &r.cache.paint[i].primitive {
            egui::epaint::Primitive::Mesh(m) => m.vertices.as_ptr(),
            _ => panic!("只画了网格"),
        };
        r.frame(1., |p| row(p, n, n));
        assert_eq!(r.cache.counts, [1, 1, 1]);
        let before = [0, 1, 2].map(|i| address(&r, i));
        assert!(r.frame(1., |p| row(p, n, SEGMENT + 1)));
        assert_eq!(address(&r, 0), before[0], "前一段原样沿用");
        assert_eq!(address(&r, 2), before[2], "后一段原样沿用");
        // 变短、变长、缩到空再回来，每一步 `frame` 都核对与重新计算的相同。
        for n in [n - 1, SEGMENT * 2, SEGMENT * 2 + 5, 1, n] {
            assert!(r.frame(1., |p| row(p, n, n)));
            assert!(!r.frame(1., |p| row(p, n, n)));
        }
        assert!(r.frame(1., |_| {}));
        assert!(r.frame(1., |p| row(p, n, n)));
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
