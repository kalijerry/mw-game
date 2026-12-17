//! Keep movement and cursor capture common to both modes. Only the local
//! logistics controls are intercepted before legacy workshop input.
use super::*;

impl Game {
    pub(super) fn freight_input(&mut self, event: &WindowEvent) -> bool {
        if self.session.world.freight().is_none()
            || !self.focused
            || self.session.panel != Panel::Play
        {
            return false;
        }
        use Key::*;
        match event {
            WindowEvent::KeyboardInput { event, .. } => matches!(
                event.physical_key,
                PhysicalKey::Code(
                    KeyE | KeyO | KeyZ | KeyG | Digit3 | Digit4 | Digit5 | Digit6 | Digit7 | Digit8
                )
            ),
            WindowEvent::MouseInput { button, state, .. }
                if self.session.locked
                    && state.is_pressed()
                    && matches!(button, MouseButton::Left | MouseButton::Right) =>
            {
                let shift = self.keys.contains(&ShiftLeft) || self.keys.contains(&ShiftRight);
                self.session.edit_pipe(*button == MouseButton::Left, shift);
                true
            }
            WindowEvent::MouseWheel { delta, .. } if self.session.locked => {
                let vertical = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y != 0.,
                    MouseScrollDelta::PixelDelta(v) => v.y != 0.,
                };
                if vertical {
                    self.session.selected ^= 1;
                }
                true
            }
            _ => false,
        }
    }
}
