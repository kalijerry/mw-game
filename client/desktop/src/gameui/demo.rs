//! 按下演示键时，借用当前物品界面的绘制列表查找鼠标下的物品。

use super::GameUi;
use mw_items::ItemId;
use mw_ui::{Data, DrawCmd, DrawList};

impl GameUi {
    pub(crate) fn demo_item(&self, cursor: (f32, f32)) -> Option<ItemId> {
        let (x, y) = (cursor.0 / self.scale, cursor.1 / self.scale);
        let mut list = DrawList::default();
        let data = Data {
            items: &self.items,
            recipes: &self.recipes,
        };
        self.ui.draw_screen(&data, self.host.inv(), None, &mut list);
        let mut found = None;
        let mut clipped = Vec::new();
        for cmd in list.cmds {
            match cmd {
                DrawCmd::PushClip { rect } => {
                    let inside = clipped.last().copied().unwrap_or(true);
                    clipped.push(inside && rect.contains(x, y));
                }
                DrawCmd::PopClip => {
                    clipped.pop();
                }
                DrawCmd::Item { rect, item, .. }
                    if clipped.last().copied().unwrap_or(true) && rect.contains(x, y) =>
                {
                    found = Some(item);
                }
                _ => {}
            }
        }
        found
    }
}
