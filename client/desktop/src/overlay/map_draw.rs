//! 地图的画法：右上角的小地图，和按 M 打开的全屏地图（拖动平移、滚轮缩放、右键加路标）。

use super::hud::HudInfo;
use super::theme_bridge::{paint_hud_panel, semibold_font, HudPalette};
use super::{Overlay, MINI_PX};
use egui::{epaint::PathShape, Align2, Color32, Painter, Pos2, Rect, Stroke};
use mw_map::{FollowMap, Image, MapCache, Viewport};
use mw_ui::i18n::tr;
use mw_world::Coord;

const MARGIN: f32 = 36.;
const HINT_H: f32 = 30.;
/// 全屏地图一个图像像素放大成几个屏幕点。
pub(super) const PIXEL: f32 = 2.;

/// 小地图的边长。矮屏幕（手机横屏）上最多占三成高，给按钮和状态留地方。
pub(crate) fn mini_side(screen_height: f32) -> f32 {
    (MINI_PX as f32 * PIXEL).min(screen_height * 0.3)
}

/// 大地图右侧可折叠图例与路标管理状态。
#[derive(Clone, Debug)]
pub struct MapState {
    pub open: bool,
    /// 全屏地图每像素多少方块。
    pub scale: f32,
    /// 地图中心相对玩家的偏移，方块。
    pub(super) pan: (f32, f32),
    /// 鼠标在屏幕上的位置，点。
    pub hover: Option<(f32, f32)>,
    /// 右侧工具栏是否展开。
    pub sidebar_open: bool,
    pub show_grid: bool,
    pub show_claims: bool,
    pub show_docks: bool,
    pub show_deaths: bool,
    pub show_waypoints: bool,
    /// 左侧「领地与队伍」抽屉是否展开。
    pub claims_drawer_open: bool,
    /// 是否处于点击大地图区块直接圈地/取消圈地模式。
    pub claim_edit: bool,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            open: false,
            scale: 1.,
            pan: (0., 0.),
            hover: None,
            sidebar_open: true,
            show_grid: true,
            show_claims: true,
            show_docks: true,
            show_deaths: true,
            show_waypoints: true,
            claims_drawer_open: false,
            claim_edit: false,
        }
    }
}

impl MapState {
    pub fn open_at_player(&mut self) {
        self.open = true;
        self.recenter();
    }

    pub fn recenter(&mut self) {
        self.pan = (0., 0.);
    }

    pub fn zoom(&mut self, steps: i32) {
        self.scale = Viewport::zoomed(self.scale, steps);
    }

    /// 鼠标拖动了 `(dx, dy)` 点：地图跟着手走。
    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.pan.0 -= dx * self.scale / PIXEL;
        self.pan.1 -= dy * self.scale / PIXEL;
    }

    /// 把地图中心对齐到给定世界坐标与当前玩家位置偏移。
    pub fn focus_world(&mut self, player: (f32, f32), target: (f32, f32)) {
        self.pan = (target.0 - player.0, target.1 - player.1);
    }
}

pub struct Gfx {
    mini: Option<egui::TextureHandle>,
    mini_map: FollowMap,
    pub(super) full: Option<egui::TextureHandle>,
    pub(super) full_key: (Coord, Coord, i32, u32, u32),
    pub(super) full_dirty: bool,
}

impl Default for Gfx {
    fn default() -> Self {
        Self {
            mini: None,
            mini_map: FollowMap::new((MINI_PX, MINI_PX)),
            full: None,
            full_key: Default::default(),
            full_dirty: false,
        }
    }
}

impl Gfx {
    /// 整份缓存换过了：两张图都整张重画。
    pub fn mark_dirty(&mut self) {
        self.mini_map.invalidate();
        self.full_dirty = true;
    }

    /// 缓存里这些列变了：小地图只补这些列，全屏地图下次整张重画。
    pub fn columns_changed(&mut self, cache: &MapCache, changed: &[(Coord, Coord)]) {
        self.mini_map.patch(cache, changed);
        self.full_dirty |= !changed.is_empty();
    }
}

pub(super) fn upload(
    ctx: &egui::Context,
    slot: &mut Option<egui::TextureHandle>,
    name: &str,
    img: &Image,
) {
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, img.height as usize],
        &img.rgba,
    );
    match slot {
        Some(t) => t.set(color, egui::TextureOptions::NEAREST),
        None => *slot = Some(ctx.load_texture(name, color, egui::TextureOptions::NEAREST)),
    }
}

/// 全屏地图在屏幕上占的矩形（点）：左上角和宽高。
pub fn full_rect(screen: (f32, f32)) -> (f32, f32, f32, f32) {
    let w = (screen.0 - MARGIN * 2.).max(PIXEL * 8.);
    let h = (screen.1 - MARGIN * 2. - HINT_H).max(PIXEL * 8.);
    (MARGIN, MARGIN, w, h)
}

pub(super) fn pos(x: f32, z: f32, v: &Viewport, origin: Pos2, k: f32) -> Pos2 {
    let (px, py) = v.to_pixel(x, z);
    Pos2::new(origin.x + px * k, origin.y + py * k)
}

/// 指向 `yaw` 方向（0 朝北，顺时针）的小三角。
pub(super) fn arrow(p: &Painter, c: Pos2, yaw: f32, r: f32) {
    arrow_of(p, c, yaw, r, Color32::from_rgb(255, 236, 120));
}

/// 换个颜色的 [`arrow`]。
pub(super) fn arrow_of(p: &Painter, c: Pos2, yaw: f32, r: f32, fill: Color32) {
    let rot = |a: f32, len: f32| {
        let t = yaw + a;
        Pos2::new(c.x + t.sin() * len, c.y - t.cos() * len)
    };
    let pts = vec![
        rot(0., r),
        rot(2.5, r * 0.8),
        rot(std::f32::consts::PI, r * 0.35),
        rot(-2.5, r * 0.8),
    ];
    p.add(PathShape::convex_polygon(
        pts,
        fill,
        Stroke::new(1.5_f32, Color32::BLACK),
    ));
}

pub(super) fn marker(p: &Painter, c: Pos2, color: Color32) {
    let r = 5.;
    let pts = vec![
        Pos2::new(c.x, c.y - r),
        Pos2::new(c.x + r, c.y),
        Pos2::new(c.x, c.y + r),
        Pos2::new(c.x - r, c.y),
    ];
    p.add(PathShape::convex_polygon(
        pts,
        color,
        Stroke::new(1_f32, Color32::BLACK),
    ));
}

impl Overlay {
    /// 小地图：右上角，北在上，玩家在中间。统一 E1 微圆角框与四方位刻度。
    pub(super) fn draw_minimap(
        &self,
        ctx: &egui::Context,
        p: &Painter,
        pal: &HudPalette,
        info: &HudInfo,
        stage: &mut mw_hudlayout::Stage,
    ) -> f32 {
        let screen = ctx.content_rect();
        let side = mini_side(screen.height());
        let rect = Rect::from_min_size(
            Pos2::new(screen.right() - side - 12., 12.),
            egui::vec2(side, side),
        );
        let frame = rect.expand(3.);
        stage.reserve(
            "minimap",
            mw_hudlayout::Layer::Hud,
            super::stage::to_layout(frame),
        );
        paint_hud_panel(p, frame, pal, pal.r1, None);
        {
            let g = &mut *self.gfx.borrow_mut();
            let center = (info.pos.x as f32, info.pos.z as f32);
            if let Some(img) = g.mini_map.follow(&self.cache, center) {
                upload(ctx, &mut g.mini, "mw-minimap", img);
            }
            if let Some(t) = &g.mini {
                p.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
            }
        }
        let view = Viewport::new(
            (info.pos.x as f32, info.pos.z as f32),
            1.,
            (MINI_PX, MINI_PX),
        );
        self.dots.draw(p, rect, info.pos.y as f32, |x, z| {
            pos(x, z, &view, rect.min, side / MINI_PX as f32)
        });
        let points = self.waypoints.list();
        let marks = points.iter().map(|w| (w.pos, pal.danger));
        let home = self.waypoints.home.map(|h| (h, pal.fluid));
        for (at, color) in marks.chain(home) {
            let c = pos(
                at[0] as f32 + 0.5,
                at[2] as f32 + 0.5,
                &view,
                rect.min,
                side / MINI_PX as f32,
            );
            if rect.contains(c) {
                marker(p, c, color);
            }
        }
        arrow(p, rect.center(), info.yaw, 7.);
        // 四方位刻度：正北暖铜强调。
        let card = semibold_font(p.ctx(), 10.5);
        p.text(
            Pos2::new(rect.center().x, rect.top() + 2.0),
            Align2::CENTER_TOP,
            tr("desk.map.north"),
            card.clone(),
            pal.accent,
        );
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 2.0),
            Align2::CENTER_BOTTOM,
            tr("desk.map.south"),
            card.clone(),
            pal.text_secondary,
        );
        p.text(
            Pos2::new(rect.left() + 3.0, rect.center().y),
            Align2::LEFT_CENTER,
            tr("desk.map.west"),
            card.clone(),
            pal.text_secondary,
        );
        p.text(
            Pos2::new(rect.right() - 3.0, rect.center().y),
            Align2::RIGHT_CENTER,
            tr("desk.map.east"),
            card,
            pal.text_secondary,
        );
        frame.bottom() + 6.
    }
}
