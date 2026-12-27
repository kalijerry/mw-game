//! 小地图：默认在右上角、北在上、玩家在中间。形状、大小、缩放、朝向见设置；按住放大键临时放大；
//! 聊天框开着时能用鼠标拖到别处，双击回到原位。

use super::hud::HudInfo;
use super::map_draw::{arrow, mini_side, upload, Gfx};
use super::map_view::{rotate, MapView};
use super::theme_bridge::HudPalette;
use super::{map_frame, Overlay};
use egui::{Color32, Mesh, Painter, Pos2, Rect, Sense, Vec2};
use mw_map::FollowMap;
use mw_ui::settings::Minimap;
use std::cell::Cell;

/// 小、中、大三档的边长，点。
const SIDES: [f32; 3] = [128., 192., 256.];
/// 放大后最多横跨多少格。
const MOST_BLOCKS: f32 = 512.;

/// 小地图这一局的状态。
#[derive(Default)]
pub(crate) struct MiniState {
    /// 设置里那份的副本，缩放和拖动先改在这里。
    pub opts: Minimap,
    /// 正按着放大键。
    pub enlarged: bool,
    /// `opts` 改过、还没写回设置。
    changed: bool,
    /// 拖动中还没折进位置的移动量。
    drag: Cell<Vec2>,
    dragging: Cell<bool>,
    reset: Cell<bool>,
}

/// 小地图下面几行信息大约要的高度（点）。
const INFO_ROOM: f32 = 70.;

impl MiniState {
    /// 放大（负）或缩小几档。
    pub fn zoom(&mut self, steps: i32) {
        self.opts.zoom(steps);
        self.changed = true;
    }

    /// 和设置对齐。返回 `true` 时设置刚被地图这边改过，该存盘了。
    pub fn sync(&mut self, saved: &mut Minimap) -> bool {
        if self.reset.take() {
            self.opts.offset = Minimap::default().offset;
            self.changed = true;
        }
        let moved = self.drag.get();
        let whole = moved.round();
        if whole != Vec2::ZERO {
            self.drag.set(moved - whole);
            self.opts.offset[0] = (self.opts.offset[0] - whole.x as i32).max(0);
            self.opts.offset[1] = (self.opts.offset[1] + whole.y as i32).max(0);
            self.changed = true;
        }
        if !self.changed {
            self.opts = *saved;
            return false;
        }
        *saved = self.opts;
        // 拖动中先不写盘，松手再存。
        self.changed = self.dragging.get();
        !self.changed
    }

    /// 这一帧地图占的方块（点）和横跨多少格。
    fn layout(&self, screen: Rect) -> (Rect, f32) {
        let o = &self.opts;
        let side = match o.size {
            1..=3 => SIDES[usize::from(o.size) - 1].min(screen.height() * 0.45),
            _ => mini_side(screen.height()),
        };
        let span = o.span as f32;
        if self.enlarged {
            let most = screen.width().min(screen.height());
            let big = if o.enlarge_full {
                most - 24.
            } else {
                most * 0.7
            };
            let blocks = (big / (side / span)).min(MOST_BLOCKS).round();
            let rect = Rect::from_center_size(screen.center(), Vec2::splat(big));
            return (rect, blocks);
        }
        // 拖到边缘或缩窗时给边框和方位字留位置，不改写保存的偏移。
        let inset = |offset: i32, span: f32| (offset as f32).max(9.).min(span - side - 9.);
        let right = inset(o.offset[0], screen.width());
        let top = inset(o.offset[1], screen.height());
        let min = Pos2::new(screen.right() - side - right, screen.top() + top);
        (Rect::from_min_size(min, Vec2::splat(side)), span)
    }
}

/// 把跟随图按投影贴上去：屏幕上每个顶点倒推出它对着图里的哪一点。
fn paste(p: &Painter, view: &MapView, texture: egui::TextureId, pixels: u32) {
    let center = view.rect.center();
    let uv = |at: Pos2| {
        let blocks = rotate(at - center, -view.turn()) / view.per_block;
        Pos2::new(0.5, 0.5) + blocks / pixels as f32
    };
    let mut mesh = Mesh::with_texture(texture);
    let rim = view.outline();
    for at in std::iter::once(center).chain(rim.iter().copied()) {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: at,
            uv: uv(at),
            color: Color32::WHITE,
        });
    }
    let n = rim.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(mesh);
}

impl Gfx {
    /// 边长 `pixels` 列的跟随图；换了大小就重来。
    fn size_mini(&mut self, pixels: u32) {
        if self.mini_px != pixels {
            self.mini_px = pixels;
            self.mini_map = FollowMap::new((pixels, pixels));
            self.mini = None;
        }
    }
}

impl Overlay {
    /// 右上角小地图连同下面的坐标、连接状态占的地方（点），给别的常驻界面避让。
    pub(crate) fn corner_rect(&self, screen: Rect) -> Option<Rect> {
        if !self.minimap || self.mini.enlarged || self.limits.no_minimap {
            return None;
        }
        let mut rect = self.mini.layout(screen).0.expand(3.);
        rect.max.y += INFO_ROOM;
        Some(rect)
    }

    /// 画小地图，返回右上角其余文字从哪个高度往下排。
    pub(super) fn draw_minimap(
        &self,
        ctx: &egui::Context,
        p: &Painter,
        pal: &HudPalette,
        info: &HudInfo,
        stage: &mut mw_hudlayout::Stage,
    ) -> f32 {
        let screen = ctx.content_rect();
        let (rect, blocks) = self.mini.layout(screen);
        let o = self.mini.opts;
        let turn = if o.rotate { -info.yaw } else { 0. };
        let center = (info.pos.x, info.pos.z);
        let view = MapView::new(
            center,
            info.pos.y,
            rect,
            rect.center(),
            rect.width() / blocks,
        )
        .shaped(turn, o.round);
        let frame = rect.expand(3.);
        if !self.mini.enlarged {
            stage.reserve(
                "minimap",
                mw_hudlayout::Layer::Hud,
                super::stage::to_layout(frame),
            );
        }
        let skinned = !o.round
            && info.skin.as_deref().is_some_and(|s| {
                s.paint_element_for_look(p, frame, "minimap_frame", pal.look, 2.0)
            });
        // 转着的方图四角要露出更远的列。
        let spare = o.rotate && !o.round;
        let pixels = if spare {
            (blocks * std::f32::consts::SQRT_2).ceil() as u32 + 2
        } else {
            blocks as u32
        };
        {
            let g = &mut *self.gfx.borrow_mut();
            g.size_mini(pixels);
            if let Some(img) = g
                .mini_map
                .follow(self.cave.shown().unwrap_or(&self.cache), center)
            {
                upload(ctx, &mut g.mini, "mw-minimap", img);
            }
            if let Some(t) = &g.mini {
                paste(p, &view, t.id(), pixels);
            }
        }
        if o.grid {
            map_frame::grid(p, &view);
        }
        self.draw_map_layers(p, &view, pal);
        arrow(p, rect.center(), view.heading(info.yaw), 7.);
        if !skinned {
            map_frame::frame(p, &view, pal);
        }
        map_frame::compass(p, &view, pal);
        self.drag_minimap(ctx, rect);
        if self.mini.enlarged {
            return 12.;
        }
        let bottom = self.draw_map_info(p, stage, pal, info, rect) + 4.;
        let up_right = rect.center().x > screen.center().x && rect.top() < screen.center().y;
        if up_right {
            bottom
        } else {
            12.
        }
    }

    fn drag_minimap(&self, ctx: &egui::Context, rect: Rect) {
        self.mini.dragging.set(false);
        if !self.chat.is_open() || self.mini.enlarged {
            return;
        }
        egui::Area::new(egui::Id::new("mw-minimap-drag"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                let hit = ui.allocate_rect(rect, Sense::click_and_drag());
                if hit.dragged() {
                    self.mini.dragging.set(true);
                    self.mini.drag.set(self.mini.drag.get() + hit.drag_delta());
                }
                if hit.double_clicked() {
                    self.mini.reset.set(true);
                }
                hit.on_hover_cursor(egui::CursorIcon::Grab);
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_moves_by_single_points_and_saves_once_released() {
        let mut m = MiniState::default();
        let mut saved = Minimap::default();
        m.dragging.set(true);
        m.drag.set(egui::vec2(-1., 1.));
        assert!(!m.sync(&mut saved));
        assert_eq!(saved.offset, [13, 13]);
        m.dragging.set(false);
        assert!(m.sync(&mut saved));
        m.reset.set(true);
        assert!(m.sync(&mut saved));
        assert_eq!(saved.offset, [12, 12]);
    }

    #[test]
    fn enlarging_keeps_the_scale_and_centers_the_map() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280., 800.));
        let mut m = MiniState::default();
        let (small, blocks) = m.layout(screen);
        assert_eq!((small.width(), blocks), (192., 96.));
        assert_eq!(small.right_top(), Pos2::new(1268., 12.));
        m.enlarged = true;
        let (big, more) = m.layout(screen);
        assert_eq!(big.center(), screen.center());
        assert_eq!(more, (big.width() / 2.).round());
    }
}
