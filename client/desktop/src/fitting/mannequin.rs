//! 预览中只推进样板人的步态和配饰，机位旋转不会给弹簧施加假速度。
use super::Motion;
use glam::DVec3;
use mw_scene::voxel::figure::{Dresser, FigureBook, FigureDraw, Outfit, Person, Style, Walkers};
use mw_scene::voxel::ChunkMesh;

#[derive(Default)]
pub(super) struct Mannequin {
    walkers: Walkers,
    dresser: Dresser,
    jump: f32,
}

impl Mannequin {
    pub(super) fn frame(
        &mut self,
        book: &FigureBook,
        outfit: Option<std::sync::Arc<Outfit>>,
        style: Style,
        action: Motion,
        dt: f32,
    ) -> (Vec<ChunkMesh>, f32) {
        let dt = dt.clamp(0., 0.1);
        self.jump = if action == Motion::Jump {
            (self.jump + dt) % 1.35
        } else {
            0.
        };
        // 腾空 0.8 秒，余下时间落地。脚底确实移动，步态器据此计算起跳和落地姿势。
        let rise = 3. * self.jump * (0.8 - self.jump).max(0.);
        let mut person = Person::standing(0, DVec3::Y * f64::from(rise), 0.);
        person.grounded = Some(rise == 0.);
        person.pace = Some(if action == Motion::Run { 6.5 } else { 0. });
        let pose = self.walkers.update(dt, &[person])[0];
        let draw = FigureDraw {
            person,
            pose,
            style,
            tiles: std::array::from_fn(|i| i as u16),
            block_light: 0,
            sky_light: 255,
            held_outline: Vec::new(),
            off_outline: Vec::new(),
            model: book.get(style),
            outfit,
        };
        (self.dresser.meshes(&[draw], 1, 0, dt).0, rise)
    }
}
