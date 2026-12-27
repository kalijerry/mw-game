//! 背包升级小窗：上面是升级格，选中一件后下面是它的名单格和两个按钮。

use mw_items::pack_upgrades::upgrade_slots;
use mw_items::{ItemRegistry, PlayerInv};

use crate::draw::Rect;
use crate::slots::{Region, Target, FILTER_MODE, FILTER_STRIDE, FILTER_SWITCH};
use crate::theme::*;

const COLS: usize = 3;
const HEAD: f32 = 28.0;
const GAP: f32 = 8.0;
const BUTTON_H: f32 = 24.0;
/// 一行说明文字。
const HINT: f32 = 16.0;

/// 身上背包的升级格数和正在设置的那件。默认值是没有背包。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bag {
    pub slots: usize,
    pub config: Option<usize>,
}

impl Bag {
    pub(crate) const LARGEST: Self = Self {
        slots: 6,
        config: Some(0),
    };

    pub(crate) fn of(reg: &ItemRegistry, player: &PlayerInv, config: Option<usize>) -> Self {
        let slots = player.back.get(0).map_or(0, |s| upgrade_slots(reg, s.item));
        let installed = player.pack_upgrades(reg).len();
        Self {
            slots,
            config: config.filter(|&i| i < installed),
        }
    }

    fn rows(self) -> f32 {
        self.slots.div_ceil(COLS) as f32
    }

    pub(crate) fn size(self) -> (f32, f32) {
        let settings = if self.config.is_some() {
            GAP + 3.0 * SLOT_SIZE + 2.0 * (BUTTON_H + 4.0)
        } else {
            0.0
        };
        (
            COLS as f32 * SLOT_SIZE + 2.0 * PAD,
            HEAD + self.rows() * SLOT_SIZE + HINT + settings + PAD,
        )
    }

    /// 说明文字的位置。
    pub(crate) fn hint_at(self, b: Rect) -> (f32, f32) {
        (b.x + PAD, b.y + HEAD + self.rows() * SLOT_SIZE + 3.0)
    }

    pub(super) fn place(self, b: Rect, out: &mut Vec<(Rect, Target)>) {
        let cell = |i: usize, y: f32| {
            let x = b.x + PAD + (i % COLS) as f32 * SLOT_SIZE;
            Rect::new(x, y + (i / COLS) as f32 * SLOT_SIZE, SLOT_SIZE, SLOT_SIZE)
        };
        let top = b.y + HEAD;
        for index in 0..self.slots {
            let region = Region::PackUpgrade;
            out.push((cell(index, top), Target { region, index }));
        }
        let Some(at) = self.config else {
            return;
        };
        let target = |i: usize| Target {
            region: Region::PackFilter,
            index: at * FILTER_STRIDE + i,
        };
        let top = top + self.rows() * SLOT_SIZE + HINT + GAP;
        for i in 0..9 {
            out.push((cell(i, top), target(i)));
        }
        let wide = COLS as f32 * SLOT_SIZE;
        let mut y = top + 3.0 * SLOT_SIZE + 4.0;
        for i in [FILTER_MODE, FILTER_SWITCH] {
            out.push((Rect::new(b.x + PAD, y, wide, BUTTON_H), target(i)));
            y += BUTTON_H + 4.0;
        }
    }
}
