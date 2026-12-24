//! 触屏按钮枚举与屏幕热区几何布局（严格满足 ADR-0010 `>= 44×44pt`）。

use egui::{pos2, vec2, Rect};
use glam::Vec2;

/// 主操作胶囊按钮边长（严格 >= 44pt）。
pub(super) const PRIMARY_SIDE: f32 = 48.;
/// 顶部工具栏与折叠侧栏按钮边长（严格 >= 44pt）。
pub(super) const RAIL_SIDE: f32 = 44.;

/// 屏幕上的触控按钮。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Jump,
    /// 点一下潜行，再点一下站起来。
    Sneak,
    /// 主交互（使用/打开）。
    Use,
    Bag,
    Pause,
    /// 折叠/展开副手、丢弃、聊天、大地图实用侧栏。
    More,
    SwapHands,
    Drop,
    Chat,
    Map,
}

pub(super) const ALWAYS_TOP: [Button; 3] = [Button::Pause, Button::Bag, Button::More];
pub(super) const FOOT_MAIN: [Button; 3] = [Button::Jump, Button::Sneak, Button::Use];
pub(super) const RAIL_ITEMS: [Button; 4] =
    [Button::Map, Button::Chat, Button::SwapHands, Button::Drop];

impl Button {
    /// 按钮屏幕矩形（所有主交互与工具按钮严格 >= 44×44pt）。
    pub(super) fn rect(self, size: Vec2) -> Rect {
        let map_left = size.x - crate::overlay::mini_side(size.y) - 12.0 - 3.0;
        let top_btn = |col: f32, y: f32| {
            let cx = map_left - 28.0 - col * 50.0;
            Rect::from_center_size(pos2(cx, y), vec2(RAIL_SIDE, RAIL_SIDE))
        };
        let main_btn = |cx: f32, cy: f32| {
            Rect::from_center_size(pos2(cx, cy), vec2(PRIMARY_SIDE, PRIMARY_SIDE))
        };
        match self {
            Button::Pause => top_btn(0.0, 30.0),
            Button::Bag => top_btn(1.0, 30.0),
            Button::More => top_btn(2.0, 30.0),
            Button::Map => top_btn(0.0, 80.0),
            Button::Chat => top_btn(1.0, 80.0),
            Button::SwapHands => top_btn(2.0, 80.0),
            Button::Drop => top_btn(3.0, 80.0),
            Button::Jump => main_btn(size.x - 34.0, size.y - 82.0),
            Button::Use => main_btn(size.x - 90.0, size.y - 82.0),
            Button::Sneak => main_btn(size.x - 34.0, size.y - 138.0),
        }
    }

    /// 按钮中心坐标（供单测定位）。
    #[cfg(test)]
    pub(super) fn at(self, size: Vec2) -> Vec2 {
        let c = self.rect(size).center();
        Vec2::new(c.x, c.y)
    }
}
