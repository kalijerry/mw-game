//! 界面的绘制分发：快捷栏、准星和当前打开的界面。

use mw_items::PlayerInv;

use crate::draw::DrawList;
use crate::hud;
use crate::machine::MachineModel;
use crate::ui::{Data, Screen, Ui};

impl Ui {
    /// 快捷栏、准星和当前界面。
    pub fn draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        hud::draw(data, player, self.size, !self.creative, out);
        self.draw_screen(data, player, machine, out);
    }

    /// 只画打开的界面，不画快捷栏和准星。外壳另有常驻界面时使用。
    pub(crate) fn screen_draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        match &self.screen {
            Screen::Hud => {
                // 外壳自己画快捷栏时也走这里，准星信息卡不能只在 `draw` 里画。
                if let Some(card) = &self.look {
                    crate::look_card::draw(card, data.items, self.size, out);
                }
            }
            Screen::Inventory(s) => s.draw(data, player, out),
            Screen::Creative(s) => s.draw(data, player, out),
            Screen::Machine(s) => {
                if let Some(m) = machine {
                    s.draw(data, player, m, out)
                }
            }
            Screen::Recipes(s) => {
                let scoped = self.scope.scoped_recipes(data.recipes);
                let scoped_data = Data {
                    items: data.items,
                    recipes: &scoped,
                };
                s.draw(&scoped_data, &player.inv, out)
            }
            Screen::Label(s) => s.draw(out),
            Screen::List(s) => s.draw(data.items, out),
            Screen::Route(s) => s.draw(data.items, out),
            Screen::Frequency(s) => s.draw(data.items, player, out),
            Screen::Tank(s) => s.draw(out),
            Screen::Site(s) => s.draw(out),
            Screen::Disposal(s) => s.draw(out),
            Screen::Vault(s) => s.draw(data.items, out),
            Screen::Drive(s) => s.draw(data.items, out),
            Screen::Menu(s) => s.draw(out),
        }
    }
}
