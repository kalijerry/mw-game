//! 在桌面的并排预览中，每眼使用相同的等比界面。控件和真实鼠标共享这一变换。
use egui::{Event, Pos2, RawInput, Vec2};

#[derive(Clone, Copy)]
pub(super) struct Layout {
    scale: f32,
    eyes: f32,
}
impl Layout {
    pub fn new(eyes: u32, lens: bool) -> Self {
        // 将四角留在测试椭圆内，含左右 3.5% 偏心。
        let width = if !lens {
            1.
        } else if eyes == 1 {
            0.68
        } else {
            0.84
        };
        Self {
            scale: width / eyes as f32,
            eyes: eyes as f32,
        }
    }

    pub fn map(self, p: Pos2, size: Vec2) -> Pos2 {
        let center = egui::vec2(size.x / self.eyes, size.y) * 0.5;
        ((p.to_vec2() - size * 0.5) * self.scale + center).to_pos2()
    }
    pub fn input(self, raw: &mut RawInput) {
        if self.scale == 1. {
            return;
        }
        let Some(rect) = raw.screen_rect else {
            return;
        };
        let size = rect.size();
        if size.x <= 0. {
            return;
        }
        let width = size.x / self.eyes;
        let offset = self.map(Pos2::ZERO, size);
        for event in &mut raw.events {
            let pos = match event {
                Event::PointerMoved(p)
                | Event::PointerButton { pos: p, .. }
                | Event::Touch { pos: p, .. } => p,
                _ => continue,
            };
            let mut p = *pos - rect.min;
            if self.eyes > 1. && p.x >= width {
                p.x -= width;
            }
            *pos = rect.min + (p - offset.to_vec2()) / self.scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_eyes_fit_the_lens_and_hit_the_same_button() {
        let layout = Layout::new(2, true);
        let size = egui::vec2(1280., 800.);
        for eye in [0., 1.] {
            for p in [Pos2::ZERO, egui::pos2(293., 83.), size.to_pos2()] {
                let mapped = layout.map(p, size);
                let uv = egui::vec2(
                    mapped.x / 320. - 1. + (0.5 - eye) * 0.07,
                    mapped.y / 400. - 1.,
                );
                assert!(uv.length() < 1.);
                let mut raw = RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
                    events: vec![Event::PointerMoved(mapped + egui::vec2(eye * 640., 0.))],
                    ..Default::default()
                };
                layout.input(&mut raw);
                let Event::PointerMoved(at) = raw.events[0] else {
                    panic!()
                };
                assert!(at.distance(p) < 0.001);
            }
        }
    }
}
