//! 画可旋转的小世界示意和快照里的实际生产状态。

use super::{sample::CRUSHER, Preview};
use egui::{Align2, Color32, FontId, Painter, Rect, Shape, Stroke};
use glam::{Vec2, Vec3};
use mw_demo_scene::{BlockSnapshot, SceneSnapshot};

impl Preview {
    pub(in crate::voxel_app) fn draw(&self, ctx: &egui::Context) {
        let width = (ctx.content_rect().width() - 32.0).clamp(128.0, 450.0);
        egui::Area::new(egui::Id::new("machine-demo"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style()).show(ui, |ui| {
                    ui.set_width(width);
                    ui.heading(&self.runner.scene().title);
                    let status = if self.error {
                        "场景运行失败"
                    } else if self.snapshot.step_index == self.snapshot.total_steps {
                        "已结束"
                    } else if self.playing {
                        "播放中"
                    } else {
                        "已暂停"
                    };
                    ui.label(format!(
                        "{status} · 第 {} / {} 步 · {:.1} 秒",
                        self.snapshot.step_index,
                        self.snapshot.total_steps,
                        self.snapshot.clock_ms as f64 / 1000.0,
                    ));
                    let height = (ctx.content_rect().height() * 0.40).clamp(80.0, 210.0);
                    let (response, painter) =
                        ui.allocate_painter(egui::vec2(width, height), egui::Sense::hover());
                    painter.rect_filled(response.rect, 6.0, ui.visuals().extreme_bg_color);
                    paint_scene(
                        &painter,
                        response.rect,
                        &self.snapshot,
                        self.orbit,
                        ui.visuals().text_color(),
                    );
                    ui.label(
                        self.snapshot
                            .caption
                            .as_deref()
                            .unwrap_or("发电机、电缆和粉碎机已就位。"),
                    );
                    if let Some(machine) = self.snapshot.machines.first() {
                        let total = |items: &[(String, u32)]| -> u64 {
                            items.iter().map(|(_, count)| u64::from(*count)).sum()
                        };
                        ui.label(format!(
                            "投料 {} · 在制 {} 批 · 产物 {}",
                            total(&machine.inputs),
                            machine.active_batches.len(),
                            total(&machine.outputs),
                        ));
                        let fraction = machine.active_batches.first().map_or(0.0, |batch| {
                            batch.progress_ms as f32 / batch.duration_ms.max(1) as f32
                        });
                        ui.add(egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).show_percentage());
                    }
                    ui.small(format!(
                        "鼠标转动视角 · 空格暂停或继续 · ← / → 单步 · 松开 {} 退出",
                        self.binding_label,
                    ));
                });
            });
    }
}

const FACES: [([usize; 4], Vec3, f32); 6] = [
    ([0, 3, 2, 1], Vec3::NEG_Z, 0.66),
    ([4, 5, 6, 7], Vec3::Z, 0.89),
    ([0, 4, 7, 3], Vec3::NEG_X, 0.72),
    ([1, 2, 6, 5], Vec3::X, 0.78),
    ([0, 1, 5, 4], Vec3::NEG_Y, 0.56),
    ([3, 7, 6, 2], Vec3::Y, 1.0),
];

fn paint_scene(painter: &Painter, rect: Rect, snap: &SceneSnapshot, orbit: Vec2, text: Color32) {
    let Some(camera) = &snap.camera else {
        return;
    };
    let yaw = camera.yaw_deg.to_radians() + orbit.x;
    let pitch = (camera.pitch_deg.to_radians() + orbit.y).clamp(0.1, 1.45);
    let (sin, cos) = yaw.sin_cos();
    let right = Vec3::new(cos, 0.0, -sin);
    let toward_viewer = Vec3::new(sin * pitch.cos(), pitch.sin(), cos * pitch.cos());
    let up = toward_viewer.cross(right);
    let scale = rect.width().min(rect.height()) / camera.distance.max(3.5);
    let center = rect.center() + egui::vec2(0.0, -2.0);
    let to_screen = |v: Vec3| center + egui::vec2(v.dot(right), -v.dot(up)) * scale;
    let position = |block: &BlockSnapshot| {
        let [x, y, z] = std::array::from_fn(|i| {
            (i128::from(block.pos[i]) - i128::from(camera.focus[i])) as f32
        });
        Vec3::new(x, y - 0.35, z)
    };

    let mut faces = Vec::new();
    let mut labels = Vec::new();
    for block in &snap.blocks {
        let (half, height, color, label) = match block.block.as_str() {
            "base:generator" => (0.43, 0.86, Color32::from_rgb(186, 129, 66), "发电机"),
            "base:cable" => (0.50, 0.26, Color32::from_rgb(191, 150, 83), "电缆"),
            CRUSHER => (0.44, 0.88, Color32::from_rgb(83, 146, 163), "粉碎机"),
            _ => (0.45, 0.90, Color32::GRAY, ""),
        };
        let [x, y, z] = position(block).to_array();
        let depth = if block.block == "base:cable" {
            0.17
        } else {
            half
        };
        let corners = [
            Vec3::new(x - half, y, z - depth),
            Vec3::new(x + half, y, z - depth),
            Vec3::new(x + half, y + height, z - depth),
            Vec3::new(x - half, y + height, z - depth),
            Vec3::new(x - half, y, z + depth),
            Vec3::new(x + half, y, z + depth),
            Vec3::new(x + half, y + height, z + depth),
            Vec3::new(x - half, y + height, z + depth),
        ];
        let selected = camera.highlight.contains(&block.pos);
        for (indices, normal, light) in FACES {
            if normal.dot(toward_viewer) <= 0.0 {
                continue;
            }
            let points = indices.map(|index| corners[index]);
            let depth = points.iter().map(|p| p.dot(toward_viewer)).sum::<f32>();
            let fill = color.gamma_multiply(light);
            let stroke = if selected {
                Stroke::new(1.5, Color32::from_rgb(244, 210, 125))
            } else {
                Stroke::new(1.0, Color32::from_black_alpha(120))
            };
            let polygon = Shape::convex_polygon(points.map(to_screen).into(), fill, stroke);
            faces.push((depth, polygon));
        }
        labels.push((to_screen(Vec3::new(x, y + height, z)), label));
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let painter = painter.with_clip_rect(rect);
    for (_, face) in faces {
        painter.add(face);
    }
    for (at, label) in labels {
        painter.text(
            at - egui::vec2(0.0, 8.0),
            Align2::CENTER_BOTTOM,
            label,
            FontId::proportional(12.0),
            text,
        );
    }
}
