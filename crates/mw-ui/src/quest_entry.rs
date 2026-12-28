//! 背包和创造物品栏左上角的任务书按钮。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::i18n::tr;
use crate::input::{Button, UiEvent};
use crate::theme::{ENERGY, PANEL_EDGE};
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;
use crate::widgets::button;

const W: f32 = 80.0;
const H: f32 = 22.0;

impl Ui {
    /// 任务书按钮的位置；没开背包或这个世界没有任务书时为 `None`。
    pub fn quest_button_rect(&self) -> Option<Rect> {
        self.quests.as_ref()?;
        let panel = match &self.screen {
            Screen::Inventory(s) => s.panel_rect(),
            Screen::Creative(s) => s.panel_rect(),
            _ => return None,
        };
        // 贴在窗口左上角外侧；上面放不下就挪到左边，再不行压在标题行上。
        let (x, y) = if panel.y >= H + 4.0 {
            (panel.x, panel.y - H - 4.0)
        } else if panel.x >= W + 4.0 {
            (panel.x - W - 4.0, panel.y)
        } else {
            (panel.x + 72.0, panel.y + 3.0)
        };
        Some(Rect::new(x, y, W, H))
    }

    fn quest_button_pointer(&self) -> (f32, f32) {
        match &self.screen {
            Screen::Inventory(s) => s.panel.pointer,
            Screen::Creative(s) => s.pointer,
            _ => (f32::MIN, f32::MIN),
        }
    }

    /// 点在按钮上：关掉背包（合成格和指针上的东西照常收回），换到任务书。
    pub(crate) fn quest_button_event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Option<Vec<UiAction>> {
        let left = matches!(
            ev,
            UiEvent::Press {
                button: Button::Left,
                ..
            }
        );
        let (x, y) = self.quest_button_pointer();
        if !left || !self.quest_button_rect()?.contains(x, y) {
            return None;
        }
        let actions = match &mut self.screen {
            Screen::Inventory(s) => s.close(data.items, player),
            Screen::Creative(s) => s.close(data, player),
            _ => return None,
        };
        let ops = self.screen_ops();
        self.left_ops.extend(ops);
        self.sounds.push(UiSound::Click);
        self.open_quests();
        Some(actions)
    }

    /// 画按钮；有奖励可领时右上角带黄点。
    pub(crate) fn draw_quest_button(&self, out: &mut DrawList) {
        let (Some(r), Some(quests)) = (self.quest_button_rect(), &self.quests) else {
            return;
        };
        let (x, y) = self.quest_button_pointer();
        button(out, r, &tr("ui.quest.title"), r.contains(x, y), true);
        if quests.claimable() > 0 {
            let dot = Rect::new(r.right() - 6.0, r.y - 3.0, 9.0, 9.0);
            out.fill(dot, ENERGY);
            out.frame(dot, PANEL_EDGE, 1.0);
        }
    }
}
