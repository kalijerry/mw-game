//! 小地图的外观与位置：形状、大小、缩放、朝向、网格、地形阴影。

use serde::{Deserialize, Serialize};

/// 小地图横跨多少格的几档，从近到远。
pub const MINIMAP_SPANS: [u32; 4] = [48, 96, 160, 256];
/// 大小的档数：自动、小、中、大。
const SIZES: u8 = 4;

/// 设置页里能改的小地图项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiniField {
    /// 圆形还是方形。
    Round,
    /// 屏幕上的大小。
    Size,
    /// 地图跟着朝向转；关掉时北在上、只转箭头。
    Rotate,
    /// 区块网格。
    Grid,
    /// 临时放大时铺满屏幕；关掉时放在屏幕中央。
    EnlargeFull,
    /// 按坡度画明暗。
    Slope,
    /// 按高度画深浅。
    Depth,
    /// 固定的地图色；关掉时取材质包贴图的颜色。
    MapColors,
    /// 头顶有实心顶时自动换洞穴图。
    Cave,
}

/// 小地图设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Minimap {
    /// 圆形。
    pub round: bool,
    /// 大小档：0 自动，1 小，2 中，3 大。
    pub size: u8,
    /// 跟着朝向转。
    pub rotate: bool,
    /// 区块网格。
    pub grid: bool,
    /// 临时放大时铺满屏幕。
    pub enlarge_full: bool,
    /// 坡度明暗。
    pub slope: bool,
    /// 高度深浅。
    pub depth: bool,
    /// 用固定的地图色。
    pub map_colors: bool,
    /// 自动洞穴图。
    pub cave: bool,
    /// 横跨多少格，取 [`MINIMAP_SPANS`] 之一。
    pub span: u32,
    /// 离屏幕右边和上边多少点。
    pub offset: [i32; 2],
}

impl Default for Minimap {
    fn default() -> Self {
        Self {
            round: false,
            size: 0,
            rotate: false,
            grid: false,
            enlarge_full: false,
            slope: true,
            depth: true,
            map_colors: false,
            cave: true,
            span: MINIMAP_SPANS[1],
            offset: [12, 12],
        }
    }
}

impl Minimap {
    /// 放大（`steps` 为负）或缩小几档。
    pub fn zoom(&mut self, steps: i32) {
        let last = MINIMAP_SPANS.len() as i32 - 1;
        let now = MINIMAP_SPANS.iter().position(|s| *s >= self.span);
        let next = now.map_or(last, |i| i as i32) + steps;
        self.span = MINIMAP_SPANS[next.clamp(0, last) as usize];
    }

    pub(super) fn is_toggle(f: MiniField) -> bool {
        f != MiniField::Size
    }

    fn flag(&mut self, f: MiniField) -> Option<&mut bool> {
        Some(match f {
            MiniField::Round => &mut self.round,
            MiniField::Rotate => &mut self.rotate,
            MiniField::Grid => &mut self.grid,
            MiniField::EnlargeFull => &mut self.enlarge_full,
            MiniField::Slope => &mut self.slope,
            MiniField::Depth => &mut self.depth,
            MiniField::MapColors => &mut self.map_colors,
            MiniField::Cave => &mut self.cave,
            MiniField::Size => return None,
        })
    }

    pub(super) fn toggle(&mut self, f: MiniField) {
        if let Some(on) = self.flag(f) {
            *on = !*on;
        }
    }

    /// 滑条位置；开关是 0 或 1。
    pub(super) fn fraction(mut self, f: MiniField) -> f32 {
        match self.flag(f) {
            Some(on) => f32::from(u8::from(*on)),
            None => f32::from(self.size.min(SIZES - 1)) / f32::from(SIZES - 1),
        }
    }

    pub(super) fn set(&mut self, f: MiniField, t: f32) {
        if f == MiniField::Size {
            self.size = (t.clamp(0., 1.) * f32::from(SIZES - 1)).round() as u8;
        }
    }

    /// 大小档的界面文字键。
    pub(super) fn size_key(self) -> &'static str {
        match self.size {
            1 => "settings.value.mini_small",
            2 => "settings.value.mini_medium",
            3 => "settings.value.mini_large",
            _ => "settings.value.mini_auto",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_stops_at_both_ends_and_size_has_four_stops() {
        let mut m = Minimap::default();
        m.zoom(-5);
        assert_eq!(m.span, 48);
        m.zoom(9);
        assert_eq!(m.span, 256);
        m.set(MiniField::Size, 0.7);
        assert_eq!(m.size, 2);
        m.toggle(MiniField::Round);
        assert_eq!(m.fraction(MiniField::Round), 1.);
    }
}
