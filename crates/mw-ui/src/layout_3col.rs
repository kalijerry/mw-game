//! 对称三栏响应式布局协调器：左 `BookmarkRail` + 中主界面 + 右 `LookupDock`。

use crate::draw::Rect;

pub const RAIL_DEFAULT: f32 = 216.0;
pub const RAIL_MIN: f32 = 96.0;
pub const DOCK_DEFAULT: f32 = 232.0;
pub const DOCK_MIN: f32 = 104.0;
pub const GAP: f32 = 6.0;
pub const EDGE: f32 = 4.0;
pub const WIDE_MIN: f32 = 1180.0;
pub const MEDIUM_MIN: f32 = 860.0;
pub const TOGGLE_W: f32 = 62.0;
pub const TOGGLE_H: f32 = 36.0;
/// 触控/移动端缩放下的最小命中区边长（逻辑像素）。
pub const TOUCH_TOGGLE_H: f32 = 44.0;
pub const MIN_HEIGHT: f32 = 200.0;
const RECIPE_WIN_W: f32 = 272.0;

/// 左侧收藏栏呈现形态：并排常驻、窄屏折叠按钮或窄屏滑出抽屉。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RailMode {
    Inline(Rect),
    Collapsed(Rect),
    Drawer { toggle: Rect, panel: Rect },
}

impl RailMode {
    pub fn panel_rect(self) -> Option<Rect> {
        match self {
            Self::Inline(r) | Self::Drawer { panel: r, .. } => Some(r),
            Self::Collapsed(_) => None,
        }
    }

    pub fn toggle_rect(self) -> Option<Rect> {
        match self {
            Self::Inline(_) => None,
            Self::Collapsed(t) | Self::Drawer { toggle: t, .. } => Some(t),
        }
    }

    pub fn primary_rect(self) -> Rect {
        match self {
            Self::Inline(r) => r,
            Self::Collapsed(t) => t,
            Self::Drawer { panel, .. } => panel,
        }
    }

    pub fn is_collapsed(self) -> bool {
        matches!(self, Self::Collapsed(_))
    }

    pub fn is_inline(self) -> bool {
        matches!(self, Self::Inline(_))
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        match self {
            Self::Inline(r) => r.contains(x, y),
            Self::Collapsed(t) => t.contains(x, y),
            Self::Drawer { toggle, panel } => toggle.contains(x, y) || panel.contains(x, y),
        }
    }
}

/// 三栏协同布局的计算结果（左栏、中主屏、右查询栏与配方弹窗安全区两两零重叠）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout3Col {
    pub rail: RailMode,
    pub center_shift: f32,
    pub center_rect: Rect,
    pub right_dock: Option<Rect>,
    /// 窄屏/触控下右侧目录的抽屉开关按钮（与左收藏栏抽屉互斥展开）。
    pub dock_toggle: Option<Rect>,
    /// 右侧目录当前是否以窄屏抽屉形态展开。
    pub dock_drawer: bool,
    pub recipe_area: Rect,
}

/// 仅计算“主屏 + 右查询栏”两栏几何，供 [`crate::lookup_dock::place`] 兼容复用。
pub fn place_dock_only(size: (f32, f32), panel: Rect) -> Option<(Rect, f32)> {
    let width = (size.0 - panel.w - 3.0 * EDGE).min(DOCK_DEFAULT).floor();
    if width < DOCK_MIN || size.1 < MIN_HEIGHT {
        return None;
    }
    let x = size.0 - width - EDGE;
    let shift = (x - EDGE - panel.right()).min(0.0).floor();
    Some((Rect::new(x, EDGE, width, size.1 - 2.0 * EDGE), shift))
}

/// 计算左收藏栏、中心主屏、右查询栏与配方弹窗区域的对称三栏布局。
pub fn compute(size: (f32, f32), panel: Rect, drawer_open: bool) -> Option<Layout3Col> {
    compute_responsive(size, panel, drawer_open, false, false)
}

/// 带窄屏左右互斥抽屉与触控命中区适配的三栏布局计算。
pub fn compute_responsive(
    size: (f32, f32),
    panel: Rect,
    rail_drawer: bool,
    dock_drawer: bool,
    touch: bool,
) -> Option<Layout3Col> {
    if size.1 < MIN_HEIGHT || size.0 < 240.0 {
        return None;
    }
    let narrow = size.0 < MEDIUM_MIN || size.0 < size.1;
    let budget_3 = size.0 - panel.w - 2.0 * EDGE - 2.0 * GAP;
    if !narrow && budget_3 >= RAIL_MIN + DOCK_MIN {
        Some(compute_inline(size, panel, budget_3))
    } else {
        Some(compute_narrow(size, panel, rail_drawer, dock_drawer, touch))
    }
}

fn compute_inline(size: (f32, f32), panel: Rect, budget: f32) -> Layout3Col {
    let (rail_w, dock_w) = if budget >= RAIL_DEFAULT + DOCK_DEFAULT {
        (RAIL_DEFAULT, DOCK_DEFAULT)
    } else {
        let t = ((budget - RAIL_MIN - DOCK_MIN)
            / ((RAIL_DEFAULT - RAIL_MIN) + (DOCK_DEFAULT - DOCK_MIN)))
            .clamp(0.0, 1.0);
        let rw = (RAIL_MIN + (RAIL_DEFAULT - RAIL_MIN) * t).floor();
        let dw = (DOCK_MIN + (DOCK_DEFAULT - DOCK_MIN) * t)
            .floor()
            .min((budget - rw).floor())
            .max(DOCK_MIN);
        (rw.min((budget - dw).floor()).max(RAIL_MIN), dw)
    };
    let h = size.1 - 2.0 * EDGE;
    let rail_rect = Rect::new(EDGE, EDGE, rail_w, h);
    let dock_rect = Rect::new(size.0 - EDGE - dock_w, EDGE, dock_w, h);
    let min_x = (rail_rect.right() + GAP).ceil();
    let max_x = (dock_rect.x - GAP - panel.w).floor();
    let cx = if min_x <= max_x {
        panel.x.clamp(min_x, max_x).floor()
    } else {
        min_x
    };
    let left = rail_rect.right() + 4.0;
    let right = dock_rect.x - 4.0;
    Layout3Col {
        rail: RailMode::Inline(rail_rect),
        center_shift: cx - panel.x,
        center_rect: Rect::new(cx, panel.y, panel.w, panel.h),
        right_dock: Some(dock_rect),
        dock_toggle: None,
        dock_drawer: false,
        recipe_area: Rect::new(left, 0.0, (right - left).max(0.0), size.1),
    }
}

fn compute_narrow(
    size: (f32, f32),
    panel: Rect,
    drawer_open: bool,
    dock_open: bool,
    touch: bool,
) -> Layout3Col {
    let th = if touch { TOUCH_TOGGLE_H } else { TOGGLE_H };
    let tw = if touch {
        TOGGLE_W.max(TOUCH_TOGGLE_H)
    } else {
        TOGGLE_W
    };
    let dock_w = (size.0 - panel.w - 2.0 * EDGE - GAP)
        .min(DOCK_DEFAULT)
        .floor();
    let inline_dock = !touch && dock_w >= DOCK_MIN;
    let mut right_dock =
        inline_dock.then(|| Rect::new(size.0 - EDGE - dock_w, EDGE, dock_w, size.1 - 2.0 * EDGE));
    let center_shift = match right_dock {
        Some(dock) => (dock.x - GAP - panel.right())
            .min(0.0)
            .floor()
            .max((EDGE - panel.x).floor()),
        None => 0.0,
    };
    let center_rect = Rect::new(panel.x + center_shift, panel.y, panel.w, panel.h);
    let toggle = place_toggle(size, center_rect, right_dock, (tw, th));
    // 窄屏下左收藏栏与右目录互斥展开，确保同时只展开一侧抽屉。
    let dock_drawer = !inline_dock && dock_open && !drawer_open;
    let dock_toggle =
        (!inline_dock).then(|| place_right_toggle(size, center_rect, toggle, (tw, th)));
    if dock_drawer {
        if let Some(dt) = dock_toggle {
            let dw = DOCK_DEFAULT
                .min(((size.0 - 2.0 * EDGE) * 0.65).floor())
                .max(DOCK_MIN);
            let dy = dt.bottom() + 4.0;
            let dh = (size.1 - dy - EDGE).max(120.0).min(size.1 - 2.0 * EDGE);
            right_dock = Some(Rect::new(
                size.0 - EDGE - dw,
                (size.1 - EDGE - dh).min(dy),
                dw,
                dh,
            ));
        }
    }
    let rail = if drawer_open {
        let dw = RAIL_DEFAULT
            .min(((size.0 - 2.0 * EDGE) * 0.65).floor())
            .max(RAIL_MIN);
        let dy = toggle.bottom() + 4.0;
        let dh = (size.1 - dy - EDGE).max(120.0).min(size.1 - 2.0 * EDGE);
        RailMode::Drawer {
            toggle,
            panel: Rect::new(EDGE, (size.1 - EDGE - dh).min(dy), dw, dh),
        }
    } else {
        RailMode::Collapsed(toggle)
    };
    let right = if inline_dock {
        right_dock.map_or(size.0 - EDGE, |d| d.x - 4.0)
    } else {
        size.0 - EDGE
    };
    let side_left = toggle.right() + 4.0;
    let recipe_area = if right - side_left >= RECIPE_WIN_W {
        Rect::new(side_left, 0.0, right - side_left, size.1)
    } else if toggle.y < size.1 * 0.5 {
        let top = toggle.bottom() + 4.0;
        Rect::new(EDGE, top, (right - EDGE).max(0.0), (size.1 - top).max(0.0))
    } else {
        Rect::new(
            EDGE,
            0.0,
            (right - EDGE).max(0.0),
            (toggle.y - 4.0).max(0.0),
        )
    };
    Layout3Col {
        rail,
        center_shift,
        center_rect,
        right_dock,
        dock_toggle,
        dock_drawer,
        recipe_area,
    }
}

fn place_toggle(
    size: (f32, f32),
    center: Rect,
    right_dock: Option<Rect>,
    (tw, th): (f32, f32),
) -> Rect {
    let clear = |r: Rect| {
        r.intersect(center).is_none() && right_dock.is_none_or(|d| r.intersect(d).is_none())
    };
    let top_left = Rect::new(EDGE, EDGE, tw, th);
    if clear(top_left) {
        return top_left;
    }
    let bot_left = Rect::new(EDGE, size.1 - EDGE - th, tw, th);
    if clear(bot_left) {
        return bot_left;
    }
    if center.y - EDGE - 2.0 >= 18.0 {
        return Rect::new(EDGE, EDGE, tw, (center.y - EDGE - 2.0).floor());
    }
    if center.x - EDGE - 2.0 >= 28.0 {
        return Rect::new(EDGE, EDGE, (center.x - EDGE - 2.0).floor(), th);
    }
    top_left
}

fn place_right_toggle(
    size: (f32, f32),
    center: Rect,
    left_toggle: Rect,
    (tw, th): (f32, f32),
) -> Rect {
    let rx = (size.0 - EDGE - tw).max(EDGE);
    let clear = |r: Rect| r.intersect(center).is_none() && r.intersect(left_toggle).is_none();
    let top_right = Rect::new(rx, EDGE, tw, th);
    if clear(top_right) {
        return top_right;
    }
    let bot_right = Rect::new(rx, size.1 - EDGE - th, tw, th);
    if clear(bot_right) {
        return bot_right;
    }
    top_right
}
