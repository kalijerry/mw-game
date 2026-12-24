//! 从 `touch` 拆出：`down`、`moved`、`up` 等。

use super::*;

impl Touch {
    /// 手指落下。`slots` 是快捷栏各格的左上角和边长。
    pub(in super::super) fn down(
        &mut self,
        id: u64,
        at: Vec2,
        size: Vec2,
        slots: &[(Vec2, f32)],
        now: Instant,
    ) -> Option<Act> {
        self.seen = true;
        self.last_size = size;
        self.fingers.retain(|f| f.id != id);
        let pt = pos2(at.x, at.y);
        let button = self
            .visible_buttons()
            .into_iter()
            .find(|b| b.rect(size).contains(pt));
        let veh_btn = self.vehicle_craft.and_then(|c| {
            vehicle_buttons(c, size)
                .into_iter()
                .find(|(_, r)| r.contains(pt))
                .map(|(b, _)| b)
        });
        let slot = slots
            .iter()
            .position(|(p, s)| (at - *p).min_element() >= 0. && (at - *p).max_element() < *s);
        let stick_free = !self.fingers.iter().any(|f| f.role == Role::Stick);
        let (role, act) = if let Some(b) = button {
            match b {
                Button::Sneak => self.sneak = !self.sneak,
                Button::More => self.rail_open = !self.rail_open,
                Button::Map | Button::Chat | Button::SwapHands | Button::Drop => {
                    self.rail_open = false;
                }
                _ => {}
            }
            (Role::Button(b), Some(Act::Press(b)))
        } else if let Some(vb) = veh_btn {
            (Role::VehicleBtn(vb), None)
        } else if self.vehicle_craft.is_some() && self.vehicle.begin_throttle(id, at, size) {
            (Role::Throttle, None)
        } else if let Some(i) = slot {
            (Role::Slot, Some(Act::Slot(i)))
        } else if self.vehicle_craft.is_none()
            && at.x < size.x * 0.4
            && at.y > size.y * 0.4
            && stick_free
        {
            (Role::Stick, None)
        } else {
            (Role::Look { digging: false }, None)
        };
        self.fingers.push(Finger {
            id,
            role,
            start: at,
            now: at,
            since: now,
            moved: false,
        });
        act
    }

    pub(in super::super) fn moved(&mut self, id: u64, at: Vec2) {
        let size = self.last_size;
        if self.vehicle.move_throttle(id, at, size) {
            return;
        }
        let Some(f) = self.fingers.iter_mut().find(|f| f.id == id) else {
            return;
        };
        let step = at - f.now;
        f.now = at;
        f.moved |= at.distance(f.start) > STILL;
        if matches!(f.role, Role::Look { .. }) && f.moved {
            self.look += step * LOOK;
        }
    }

    /// 手指抬起。短按而且没挪动算轻点。
    pub(in super::super) fn up(&mut self, id: u64, now: Instant) -> Option<Act> {
        self.vehicle.end_throttle(id);
        let i = self.fingers.iter().position(|f| f.id == id)?;
        let f = self.fingers.remove(i);
        let tap = f.role == (Role::Look { digging: false }) && !f.moved && now - f.since < HOLD;
        tap.then_some(Act::Use)
    }

    /// 被系统手势打断：当作没按过。
    pub(in super::super) fn cancel(&mut self, id: u64) {
        self.vehicle.end_throttle(id);
        self.fingers.retain(|f| f.id != id);
    }

    /// 每帧取一次。视角增量取走后清零。
    pub(in super::super) fn take(&mut self, now: Instant) -> Held {
        let mut held = Held {
            look: std::mem::take(&mut self.look),
            sneak: if self.vehicle_craft.is_some() {
                false
            } else {
                self.sneak
            },
            ..Held::default()
        };
        if self.vehicle_craft.is_some() {
            held.walk.y = self.vehicle.throttle;
        }
        for f in &mut self.fingers {
            match &mut f.role {
                Role::Stick => {
                    let push = ((f.now - f.start) / STICK).clamp_length_max(1.);
                    held.walk = Vec2::new(push.x, -push.y);
                    held.sprint = held.walk.y > 0. && push.length() >= SPRINT;
                }
                Role::Look { digging } => {
                    *digging |= !f.moved && now - f.since >= HOLD;
                    held.dig |= *digging;
                }
                Role::Button(Button::Jump) => held.jump = true,
                Role::VehicleBtn(VehicleBtn::SteerLeft) => held.walk.x -= 1.0,
                Role::VehicleBtn(VehicleBtn::SteerRight) => held.walk.x += 1.0,
                Role::VehicleBtn(VehicleBtn::Primary) => held.jump = true,
                Role::VehicleBtn(VehicleBtn::Secondary) => held.sprint = true,
                Role::VehicleBtn(VehicleBtn::Dismount) => held.sneak = true,
                Role::Button(_) | Role::Slot | Role::Throttle => {}
            }
        }
        held.walk.x = held.walk.x.clamp(-1.0, 1.0);
        held
    }
}
