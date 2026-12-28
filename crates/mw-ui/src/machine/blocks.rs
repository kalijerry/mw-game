//! 「玻璃」外观的机器分区底板：储能与流体一块、加工一块，格子和量表画在上面。

use super::{GaugeKind, MachineModel, MachineScreen};
use crate::draw::{Color, DrawList, Rect};
use crate::skin::Look;
use crate::theme::SLOT_SIZE;
use crate::tokens::Radius;

/// 底板比内容外扩多少。
const MARGIN: f32 = 6.0;
const FILL: Color = Color::rgba(255, 255, 255, 9);
const EDGE: Color = Color::rgba(255, 255, 255, 18);

fn union(a: Option<Rect>, b: Rect) -> Option<Rect> {
    let Some(a) = a else { return Some(b) };
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    let (r, d) = (a.right().max(b.right()), a.bottom().max(b.bottom()));
    Some(Rect::new(x, y, r - x, d - y))
}

/// 左侧仪表与加工区各占的范围（相对机器区）；仪表和格子叠在一起时只给一块。
fn split(machine: &dyn MachineModel) -> [Option<Rect>; 2] {
    let spec = machine.spec();
    let slot = |s: &crate::machine_spec::SlotSpec| Rect::new(s.x, s.y, SLOT_SIZE, SLOT_SIZE);
    let mut work = spec.slots.iter().map(slot).fold(None, union);
    let mut side = None;
    for g in spec.gauges.iter().filter(|g| g.rect.w > 0.0) {
        if g.kind == GaugeKind::Progress {
            // 进度条下面还有一行百分比。
            let r = Rect::new(g.rect.x, g.rect.y, g.rect.w, g.rect.h + 16.0);
            work = union(work, r);
        } else {
            side = union(side, g.rect);
        }
    }
    match (side, work) {
        (Some(s), Some(w)) if s.right() + 2.0 * MARGIN > w.x => [union(Some(s), w), None],
        both => [both.0, both.1],
    }
}

impl MachineScreen {
    /// 画分区底板；其他外观和没有加工区的窗口不画。
    pub(super) fn draw_blocks(&self, machine: &dyn MachineModel, out: &mut DrawList) {
        if out.look != Look::Glass || machine.sortable() || machine.is_storage() {
            return;
        }
        for r in split(machine).into_iter().flatten() {
            let at = Rect::new(self.origin.0 + r.x, self.origin.1 + r.y, r.w, r.h).inset(-MARGIN);
            // 靠边的内容外扩后不能越过窗口边。
            let x = at.x.max(self.rect.x + 4.0);
            let right = at.right().min(self.rect.right() - 4.0);
            let card = Rect::new(x, at.y, right - x, at.h);
            out.fill_rounded(card, Radius::R2.corners(), FILL);
            out.frame_rounded(card, Radius::R2.corners(), EDGE, 1.0);
        }
    }
}
