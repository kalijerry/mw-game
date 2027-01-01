//! 影视云层。预设只改变云形，不覆盖画质预算、天气或时间。
use serde::{Deserialize, Serialize};

/// 云量、平展度、高度比例和细节侵蚀比例。顺序与云形菜单一致。
pub const SHAPES: [[f32; 4]; 7] = [
    [0.58, 0.08, 1.10, 0.90],
    [0.38, 0.30, 0.80, 1.30],
    [0.74, 0.95, 0.70, 0.55],
    [0.48, 0.15, 1.00, 1.00],
    [0.52, 0.40, 0.85, 0.45],
    [0.72, 0.00, 1.50, 1.25],
    [0.78, 0.72, 1.20, 0.85],
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudPrefs {
    /// 预设下标，最后一项使用自定义值。
    pub style: usize,
    pub custom: [f32; 4],
    pub orders: u8,
    pub km: u16,
    pub checkerboard: bool,
    pub guard: bool,
    pub stained: bool,
}

impl Default for CloudPrefs {
    fn default() -> Self {
        Self {
            style: 0,
            custom: SHAPES[0],
            orders: 8,
            km: 80,
            checkerboard: true,
            guard: true,
            stained: true,
        }
    }
}

impl CloudPrefs {
    pub const CUSTOM: usize = SHAPES.len();
    pub const BOUNDS: [(f32, f32); 4] = [(0., 1.), (0., 1.), (0.5, 1.5), (0.3, 1.5)];
    pub const ORDERS: [u8; 5] = [1, 2, 3, 4, 8];

    pub fn shape(&self) -> [f32; 4] {
        SHAPES.get(self.style).copied().unwrap_or(self.custom)
    }

    pub(crate) fn clamp(&mut self) {
        self.style = self.style.min(Self::CUSTOM);
        self.km = self.km.clamp(20, 160);
        if !Self::ORDERS.contains(&self.orders) {
            self.orders = Self::default().orders;
        }
        for (i, (lo, hi)) in Self::BOUNDS.into_iter().enumerate() {
            let v = self.custom[i];
            self.custom[i] = if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                SHAPES[0][i]
            };
        }
    }
}
