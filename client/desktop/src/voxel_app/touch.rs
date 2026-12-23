//! 触屏操作：左下角摇杆走路，其余地方拖动转视角，轻点使用或放置，按住不动挖掘；
//! 支持可折叠实用功能侧栏（副手/丢弃/聊天/大地图）与载具触屏驾驶模式（ADR-0010 热区 >= 44pt）。

mod buttons;
mod draw;
mod play;
mod vehicle;

pub(super) use buttons::Button;
use buttons::{ALWAYS_TOP, FOOT_MAIN, RAIL_ITEMS};
use egui::{pos2, Rect};
use glam::Vec2;
use mw_play::Craft;
use std::time::{Duration, Instant};
use vehicle::{throttle_rect, vehicle_buttons, VehicleBtn, VehicleTouch};

/// 摇杆推到底的距离。
const STICK: f32 = 56.;
/// 推过这个比例算疾跑。
const SPRINT: f32 = 0.95;
/// 手指挪动不超过它才算没动。
const STILL: f32 = 10.;
/// 按住不动这么久开始挖。
const HOLD: Duration = Duration::from_millis(280);
/// 手指挪一点相当于鼠标挪多少。
const LOOK: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Stick,
    Look {
        digging: bool,
    },
    Button(Button),
    VehicleBtn(VehicleBtn),
    Throttle,
    /// 点在快捷栏上，按下时就已经选中。
    Slot,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    id: u64,
    role: Role,
    start: Vec2,
    now: Vec2,
    since: Instant,
    moved: bool,
}

/// 手指落下或抬起时立刻要做的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// 用手里的东西，或点一下方块。
    Use,
    Slot(usize),
    Press(Button),
}

/// 这一帧按着的东西。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Held {
    /// 向右、向前，长度不超过 1。
    pub walk: Vec2,
    pub sprint: bool,
    pub jump: bool,
    pub sneak: bool,
    pub dig: bool,
    /// 从上次取走起视角该转多少，单位同鼠标。
    pub look: Vec2,
}

/// 全部手指的状态。
pub(super) struct Touch {
    /// 画不画按钮。手机上一直画，电脑上用过触屏才画。
    seen: bool,
    fingers: Vec<Finger>,
    sneak: bool,
    look: Vec2,
    /// 实用工具侧栏是否展开。
    rail_open: bool,
    /// 当前乘坐载具类型（`Some` 时自动切换为载具触屏驾驶布局）。
    vehicle_craft: Option<Craft>,
    vehicle: VehicleTouch,
    /// 最近一次记录的屏幕尺寸，用于油门滑块拖动换算。
    last_size: Vec2,
}

impl Default for Touch {
    fn default() -> Self {
        Self {
            seen: cfg!(target_os = "android"),
            fingers: Vec::new(),
            sneak: false,
            look: Vec2::ZERO,
            rail_open: false,
            vehicle_craft: None,
            vehicle: VehicleTouch::default(),
            last_size: Vec2::new(900.0, 410.0),
        }
    }
}

impl Touch {
    pub(super) fn seen(&self) -> bool {
        self.seen
    }

    /// 同步当前载具状态；上下车切换时自动清理残留触控手势。
    pub(super) fn set_vehicle(&mut self, craft: Option<Craft>) {
        if self.vehicle_craft != craft {
            self.vehicle_craft = craft;
            self.vehicle.clear();
            self.fingers
                .retain(|f| !matches!(f.role, Role::VehicleBtn(_) | Role::Throttle | Role::Stick));
        }
    }

    /// 返回当前模式下所有可见的常规按钮。
    pub(super) fn visible_buttons(&self) -> Vec<Button> {
        let mut out = Vec::with_capacity(10);
        out.extend_from_slice(&ALWAYS_TOP);
        if self.rail_open {
            out.extend_from_slice(&RAIL_ITEMS);
        }
        if self.vehicle_craft.is_none() {
            out.extend_from_slice(&FOOT_MAIN);
        }
        out
    }

    /// 当前可见的所有触屏控件外包矩形（用于登记进 `Stage` 防撞）。
    pub(super) fn button_rects(&self, size: Vec2) -> Vec<Rect> {
        if !self.seen {
            return Vec::new();
        }
        let mut rects: Vec<Rect> = self
            .visible_buttons()
            .into_iter()
            .map(|b| b.rect(size))
            .collect();
        if let Some(craft) = self.vehicle_craft {
            rects.push(throttle_rect(size));
            rects.extend(vehicle_buttons(craft, size).into_iter().map(|(_, r)| r));
        }
        rects
    }

    /// 界面打开或切到后台：忘掉全部手指，不再走也不再挖。
    pub(super) fn clear(&mut self) {
        self.fingers.clear();
        self.look = Vec2::ZERO;
        self.sneak = false;
        self.vehicle.clear();
    }

    /// 手指落下。`slots` 是快捷栏各格的左上角和边长。
    pub(super) fn down(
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

    pub(super) fn moved(&mut self, id: u64, at: Vec2) {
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
    pub(super) fn up(&mut self, id: u64, now: Instant) -> Option<Act> {
        self.vehicle.end_throttle(id);
        let i = self.fingers.iter().position(|f| f.id == id)?;
        let f = self.fingers.remove(i);
        let tap = f.role == (Role::Look { digging: false }) && !f.moved && now - f.since < HOLD;
        tap.then_some(Act::Use)
    }

    /// 被系统手势打断：当作没按过。
    pub(super) fn cancel(&mut self, id: u64) {
        self.vehicle.end_throttle(id);
        self.fingers.retain(|f| f.id != id);
    }

    /// 每帧取一次。视角增量取走后清零。
    pub(super) fn take(&mut self, now: Instant) -> Held {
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

#[cfg(test)]
mod tests;
