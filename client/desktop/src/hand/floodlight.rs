//! 手持探照灯的局部光斑。跟随选中的物品，切换时不等待手部动画播完。

use super::View;
use glam::Vec3;
use mw_graphics::voxel::lighting::{Beam, LocalLight};
use mw_items::tools_floodlights_later::BEAM_LENGTH;

impl View<'_> {
    pub(super) fn floodlight(&self) -> Option<LocalLight> {
        let (at, forward) = self.aim?;
        let key = self.items.get(self.held?.item).key.as_str();
        if !matches!(key, "floodlight" | "base:floodlight") {
            return None;
        }
        Some(LocalLight {
            id: 1,
            at,
            color: Vec3::new(1., 0.91, 0.76),
            intensity: 9.,
            range: BEAM_LENGTH as f32,
            beam: Beam::Spot {
                direction: forward.try_normalize()?,
                inner: 10_f32.to_radians(),
                outer: 18_f32.to_radians(),
            },
        })
    }
}

#[cfg(all(test, feature = "factory"))]
mod tests {
    use super::*;
    use glam::DVec3;
    use mw_items::ItemStack;

    #[test]
    fn follows_the_player_even_with_a_different_camera_and_stops_on_switch_or_death() {
        let (items, _) = mw_play::default_items().unwrap();
        let hold = |key| Some(ItemStack::new(items.id(key).unwrap(), 1));
        let eye = DVec3::new(1_000_000_000.25, 12., 2.);
        let mut view = View {
            outfit: ("", Default::default()),
            held: hold("floodlight"),
            off: None,
            items: &items,
            eye: DVec3::ZERO,
            forward: Vec3::Z,
            up: Vec3::Y,
            aim: Some((eye, Vec3::NEG_X)),
            shown: false,
            input: Default::default(),
        };
        let spot = view.floodlight().unwrap();
        assert_eq!(spot.at, eye);
        let Beam::Spot { direction, .. } = spot.beam else {
            panic!("探照灯应沿视线投光");
        };
        assert_eq!(direction, Vec3::NEG_X);
        view.held = hold("torch");
        assert!(view.floodlight().is_none());
        view.held = None;
        assert!(view.floodlight().is_none());
        view.held = hold("floodlight");
        view.aim = None;
        assert!(view.floodlight().is_none());
    }
}
