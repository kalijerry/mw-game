//! 远端玩家的头顶姓名，和叠在场景里的转向小方块。身体走体素渲染器的动态网格，见
//! `mw_scene::voxel::figure`。
use crate::{view::Lens, Frame, Renderer};
use egui::{Color32, FontId, Rect};
use glam::{DVec3, Mat4, Quat, Vec3};
use mw_scene::scene::Cube;
use std::sync::Arc;

/// 一名玩家头顶的姓名挂在哪。
pub struct Avatar<'a> {
    /// 脚底中心。
    pub feet: DVec3,
    /// 脚下的地面怎么歪：站在会转的结构上时头朝哪，平地是不转。
    pub turn: Quat,
    /// 遮挡、太远时不绘制姓名。
    pub label: Option<&'a str>,
}

impl Renderer {
    /// 给即将提交的这一帧加一些转过的小方块，尺寸是转之前的。提交后清空。
    pub fn add_turned(&mut self, cubes: &[(Cube, Quat)]) {
        self.avatars.extend_from_slice(cubes);
    }
}

/// 将可见姓名投影到界面。使用当前帧视野、窗口宽高比和远裁剪面。
pub fn draw_names(ctx: &egui::Context, frame: &Frame<'_>, players: &[Avatar<'_>]) {
    if players.is_empty() {
        return;
    }
    let mut tags = Tags::new(ctx, frame, "players");
    for player in players {
        let Some(name) = player.label else {
            continue;
        };
        let above = (player.turn * Vec3::Y * 1.99).as_dvec3();
        if let Some((rect, text)) = tags.lay(player.feet + above, name) {
            tags.paint(rect, text);
        }
    }
}

/// 在世界里的定点上挂文字牌（中心点、文字）。挤在一起时只留近的，走近了其余的就露出来。
pub fn draw_signs(ctx: &egui::Context, frame: &Frame<'_>, signs: &[(DVec3, String)]) {
    if signs.is_empty() {
        return;
    }
    let mut tags = Tags::new(ctx, frame, "signs");
    let mut order: Vec<_> = signs.iter().collect();
    order.sort_by(|a, b| {
        let far = |s: &(DVec3, String)| s.0.distance_squared(frame.eye);
        far(a).total_cmp(&far(b))
    });
    let mut taken: Vec<Rect> = Vec::new();
    for (at, text) in order {
        let Some((rect, text)) = tags.lay(*at, text) else {
            continue;
        };
        // 名字长的和邻座撞上时抬高一行再试，仍撞上才让给近的。
        let lift = egui::vec2(0., rect.height() + 2. * PADDING.y + 1.);
        let free = |r: &Rect| !taken.iter().any(|t| t.intersects(r.expand2(PADDING)));
        let Some(rect) = [rect, rect.translate(-lift)].into_iter().find(free) else {
            continue;
        };
        taken.push(rect.expand2(PADDING));
        tags.paint(rect, text);
    }
}

/// 文字四周的底板留白。
const PADDING: egui::Vec2 = egui::vec2(6., 2.);

/// 一帧里画文字牌用的相机和画笔。
struct Tags {
    screen: Rect,
    camera: Mat4,
    eye: DVec3,
    painter: egui::Painter,
}

impl Tags {
    fn new(ctx: &egui::Context, frame: &Frame<'_>, layer: &str) -> Self {
        let screen = ctx.viewport_rect();
        // 以视点为原点算，离世界原点很远时名字也不抖。
        let camera = Lens::new(frame, [screen.width() as u32, screen.height() as u32]).eye_proj();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new(layer),
        ));
        Self {
            screen,
            camera,
            eye: frame.eye,
            painter,
        }
    }

    /// `at` 落在画面里时，文字该画在哪。
    fn lay(&self, at: DVec3, text: &str) -> Option<(Rect, Arc<egui::Galley>)> {
        let point = self.camera * (at - self.eye).as_vec3().extend(1.);
        if point.w <= 0. || point.z < 0. || point.z > point.w {
            return None;
        }
        let uv = point.truncate() / point.w;
        if uv.x.abs() > 1. || uv.y.abs() > 1. {
            return None;
        }
        let screen = self.screen;
        let center =
            screen.center() + egui::vec2(uv.x * screen.width(), -uv.y * screen.height()) * 0.5;
        let text =
            self.painter
                .layout_no_wrap(text.to_owned(), FontId::proportional(14.), Color32::WHITE);
        Some((Rect::from_center_size(center, text.size()), text))
    }

    fn paint(&mut self, rect: Rect, text: Arc<egui::Galley>) {
        self.painter
            .rect_filled(rect.expand2(PADDING), 4., Color32::from_black_alpha(175));
        self.painter.galley(rect.min, text, Color32::WHITE);
    }
}
