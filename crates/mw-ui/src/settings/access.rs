//! 可达性页的开关：取值与翻转，以及防晕模式对景深的覆盖。

use super::{Field, Settings};
use crate::keybinds::accessibility::HoldMode;

fn flip_hold(mode: &mut HoldMode) {
    *mode = match *mode {
        HoldMode::Hold => HoldMode::Toggle,
        HoldMode::Toggle => HoldMode::Hold,
    };
}

impl Settings {
    /// 翻转可达性页上的开关和按住 / 切换模式。
    pub(super) fn flip_access(&mut self, f: Field) {
        match f {
            Field::SneakMode => flip_hold(&mut self.accessibility.sneak_mode),
            Field::SprintMode => flip_hold(&mut self.accessibility.sprint_mode),
            _ => {
                if let Some(on) = self.access_switch(f) {
                    *on = !*on;
                }
            }
        }
    }

    /// 这一刻要不要景深：防晕模式下一律不要。
    pub fn shows_depth_blur(&self) -> bool {
        self.depth_blur && !self.accessibility.comfort
    }

    /// `f` 是这里管的开关时给出它。
    fn access_switch(&mut self, f: Field) -> Option<&mut bool> {
        let a = &mut self.accessibility;
        match f {
            Field::Comfort => Some(&mut a.comfort),
            Field::ReducedMotion => Some(&mut a.reduced_motion),
            Field::SprintFov => Some(&mut a.sprint_fov),
            Field::VehicleTilt => Some(&mut a.vehicle_tilt),
            Field::BlastShake => Some(&mut a.blast_shake),
            Field::InvertMouseY => Some(&mut a.invert_mouse_y),
            Field::InvertPadY => Some(&mut a.invert_pad_y),
            Field::ToggleAttack => Some(&mut a.toggle_attack),
            Field::ToggleUse => Some(&mut a.toggle_use),
            _ => None,
        }
    }

    /// 同 [`Self::access_switch`]，只读。
    pub(super) fn access_value(&self, f: Field) -> Option<bool> {
        let a = &self.accessibility;
        match f {
            Field::Comfort => Some(a.comfort),
            Field::ReducedMotion => Some(a.reduced_motion),
            Field::SprintFov => Some(a.sprint_fov),
            Field::VehicleTilt => Some(a.vehicle_tilt),
            Field::BlastShake => Some(a.blast_shake),
            Field::InvertMouseY => Some(a.invert_mouse_y),
            Field::InvertPadY => Some(a.invert_pad_y),
            Field::ToggleAttack => Some(a.toggle_attack),
            Field::ToggleUse => Some(a.toggle_use),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comfort_overrides_without_forgetting_the_saved_choices() {
        let mut s = Settings {
            depth_blur: true,
            ..Settings::default()
        };
        s.toggle(Field::Comfort);
        assert!(!s.accessibility.shakes_on_blast() && !s.accessibility.tilts_with_vehicle());
        assert!(!s.accessibility.widens_on_sprint() && !s.shows_depth_blur());
        s.toggle(Field::Comfort);
        assert!(s.accessibility.shakes_on_blast() && s.accessibility.widens_on_sprint());
        assert!(s.shows_depth_blur() && s.fraction(Field::SprintFov) == 1.0);
    }
}
