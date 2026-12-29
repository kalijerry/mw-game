//! 机器窗口的旁侧按钮和空格里的淡影：设备给出文字和图标，窗口只管画和点。

use super::{MachineModel, MachineScreen};
use crate::console_frame::draw_console_button;
use crate::draw::{Color, DrawList, Rect};
use crate::slots::Region;
use crate::theme::{ACCENT, WARN};
use crate::widgets::{tooltip, ButtonVariant};
use mw_items::ItemRegistry;

/// 三个按钮在机器区里的纵向位置；中间偏下那格留给配方按钮。
const TOPS: [f32; 3] = [0.0, 28.0, 88.0];

impl MachineScreen {
    fn side_rect(&self, i: usize) -> Rect {
        Rect::new(self.origin.0 + 130.0, self.origin.1 + TOPS[i], 92.0, 22.0)
    }

    /// 点中旁侧按钮就交给设备，返回是否点中。
    pub(super) fn side_click(&self, machine: &mut dyn MachineModel) -> bool {
        let (x, y) = self.panel.pointer;
        let count = machine.buttons().len().min(TOPS.len());
        let hit = (0..count).find(|&i| self.side_rect(i).contains(x, y));
        if let Some(i) = hit {
            machine.press(i);
        }
        hit.is_some()
    }

    pub(super) fn draw_side(&self, machine: &dyn MachineModel, out: &mut DrawList) {
        let (x, y) = self.panel.pointer;
        for (i, label) in machine.buttons().iter().enumerate().take(TOPS.len()) {
            let r = self.side_rect(i);
            let hover = r.contains(x, y);
            draw_console_button(out, r, label, ButtonVariant::Secondary, None, hover, true);
        }
    }

    /// 空着的机器格里画要放的东西，指上去写名字。
    pub(super) fn draw_slot_ghosts(
        &self,
        reg: &ItemRegistry,
        machine: &dyn MachineModel,
        out: &mut DrawList,
    ) {
        let tint = out.look.text(WARN).with_alpha(32);
        let border = out.look.text(ACCENT).with_alpha(150);
        let (x, y) = self.panel.pointer;
        let mut hint = None;
        for &(rect, target) in &self.panel.slots {
            if target.region != Region::Machine || machine.inv().get(target.index).is_some() {
                continue;
            }
            let Some(item) = machine.ghost(target.index) else {
                continue;
            };
            out.fill(rect.inset(2.0), tint);
            out.frame(rect.inset(1.0), border, 1.0);
            let color = Color::rgb(reg.get(item).color).with_alpha(115);
            out.item(rect.inset(4.0), item, color);
            if rect.contains(x, y) {
                hint = Some(crate::i18n::item_def_name(reg.get(item)));
            }
        }
        if let Some(name) = hint {
            tooltip(out, &name, x, y, self.size);
        }
    }
}
