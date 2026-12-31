//! 绘制缓存：当命令、皮肤区间、外观、裁切与字体图集均未变化时直接复用已排版图形。

use egui::{Color32, FontId, Galley, LayerId, Painter, Rect, Shape, Vec2};
use mw_ui::draw::{DrawCmd, DrawList, SkinSpan};
use mw_ui::skin::Look;
use std::sync::Arc;

use crate::icons::IconSource;
use crate::paint::{backdrop, paint_with_skin};
use crate::skin::GuiSkin;

/// 除绘制命令外，决定图形长什么样的全部条件。
#[derive(Clone, Copy, PartialEq)]
struct Place {
    scale: f32,
    origin: Vec2,
    pixels_per_point: f32,
    clip: Rect,
    layer: LayerId,
    skin_rev: u64,
    icons_rev: u64,
    look: Look,
    backdrop: Option<Rect>,
}

/// 记住上一帧的绘制命令、皮肤区间与带裁切矩形的图形：静止帧直接沿用，动效/皮肤变化时重绘。
#[derive(Default)]
pub struct PaintCache {
    cmds: Vec<DrawCmd>,
    skins: Vec<SkinSpan>,
    place: Option<Place>,
    shapes: Vec<(Rect, Shape)>,
    /// 用来发现字体图集重建的探针文字，见 [`PaintCache::paint_with_skin`]。
    probe: Option<Arc<Galley>>,
}

impl PaintCache {
    /// 画出 `list`，效果与 [`crate::paint`] 相同。`list` 的内容会被取走。
    pub fn paint(
        &mut self,
        painter: &Painter,
        list: &mut DrawList,
        scale: f32,
        origin: Vec2,
        icons: &dyn IconSource,
    ) {
        self.paint_with_skin(painter, list, scale, origin, icons, None);
    }

    /// 画出 `list` 并应用可选的材质包界面皮肤。`list` 的内容会被取走。
    pub fn paint_with_skin(
        &mut self,
        painter: &Painter,
        list: &mut DrawList,
        scale: f32,
        origin: Vec2,
        icons: &dyn IconSource,
        skin: Option<&GuiSkin>,
    ) {
        let ctx = painter.ctx();
        let probe = painter.layout_no_wrap("·".into(), FontId::proportional(10.), Color32::WHITE);
        let place = Place {
            scale,
            origin,
            pixels_per_point: ctx.pixels_per_point(),
            clip: painter.clip_rect(),
            layer: painter.layer_id(),
            skin_rev: skin.map_or(0, GuiSkin::revision),
            icons_rev: icons.revision(),
            look: list.look(),
            backdrop: backdrop::viewport(ctx, list.look()),
        };
        let fresh = self.place == Some(place)
            && self.probe.as_ref().is_some_and(|p| Arc::ptr_eq(p, &probe))
            && self.cmds == list.cmds
            && self.skins == list.skins;
        if fresh {
            for (clip, shape) in &self.shapes {
                painter.with_clip_rect(*clip).add(shape.clone());
            }
            return;
        }
        let drawn = |g: &egui::layers::GraphicLayers| {
            g.get(place.layer).map_or(0, |l| l.all_entries().len())
        };
        let before = ctx.graphics(drawn);
        paint_with_skin(painter, list, scale, origin, icons, skin);
        self.shapes.clear();
        ctx.graphics(|g| {
            let entries = g.get(place.layer).into_iter().flat_map(|l| l.all_entries());
            self.shapes
                .extend(entries.skip(before).map(|c| (c.clip_rect, c.shape.clone())));
        });
        std::mem::swap(&mut self.cmds, &mut list.cmds);
        std::mem::swap(&mut self.skins, &mut list.skins);
        (self.place, self.probe) = (Some(place), Some(probe));
    }
}
