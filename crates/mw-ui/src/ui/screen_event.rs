//! 从 `ui` 拆出：`screen_event`、`draw`。

use super::*;

impl Ui {
    /// `machine` 仅在机器界面打开时使用。
    pub(crate) fn screen_event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&mut dyn MachineModel>,
    ) -> Vec<UiAction> {
        // 背包键和 Esc 一样关窗。打字时宿主按文字送来，走不到这里。
        let esc = UiEvent::Key(Key::Escape);
        let shut = matches!(ev.key_info(), Some((Key::Inventory, _))) && self.screen.esc_alias();
        let ev = if shut { &esc } else { ev };
        let legacy = ev.legacy();
        let reduced = self.settings.accessibility.reduced_motion;
        if let Some(actions) = self.quest_button_event(&legacy, data, player) {
            return actions;
        }
        let actions = match &mut self.screen {
            Screen::Hud => return self.hud_event(ev, data, player),
            Screen::Inventory(s) => s.event(&legacy, data, player),
            Screen::Creative(s) => s.event(&legacy, data, player),
            Screen::Machine(s) => match machine {
                Some(m) => {
                    s.set_reduced_motion(self.settings.accessibility.reduces_motion());
                    s.event(&legacy, data, player, m)
                }
                None => vec![UiAction::Closed],
            },
            Screen::Recipes(s) => {
                let scoped = self.scope.scoped_recipes(data.recipes);
                let scoped_data = Data {
                    items: data.items,
                    recipes: &scoped,
                };
                let actions = s.event(&legacy, &scoped_data);
                if let Some(item) = s.take_flow() {
                    self.open_flow(&scoped_data, &mw_items::flow::Res::Item(item));
                }
                actions
            }
            Screen::Label(s) => s.event(&legacy),
            Screen::External => match ev.key_info() {
                Some((Key::Escape, _)) => vec![UiAction::Closed],
                _ => Vec::new(),
            },
            Screen::List(s) => s.event_with(&legacy, data.items),
            Screen::Form(s) => s.event_with(&legacy, data.items),
            Screen::Route(s) => s.event_with(&legacy, data.items),
            Screen::Frequency(s) => s.event(&legacy, data.items, player),
            Screen::Tank(s) => s.event_with_bag(&legacy, data.items, player),
            Screen::Site(s) => s.event_with_bag(&legacy, data.items, player),
            Screen::Disposal(s) => s.event(&legacy),
            Screen::Casting(s) => s.event(&legacy),
            Screen::Cartography(s) => s.event(&legacy),
            Screen::Enchant(s) => s.event(&legacy),
            Screen::Fleet(s) => s.event(&legacy),
            Screen::Vault(s) => s.event(ev, data.items, player),
            Screen::Drive(s) => s.event(&legacy),
            Screen::Cabinet(s) => s.event(&legacy),
            Screen::Pattern(s) => s.event(ev, data.items),
            Screen::Providers(s) => s.event_with_bag(&legacy, data.items, player),
            Screen::Order(s) => {
                if let UiEvent::Tick { dt } = *ev {
                    s.tick(dt, reduced);
                    Vec::new()
                } else {
                    s.event(&legacy)
                }
            }
            Screen::Quests => match &mut self.quests {
                Some(s) => s.event(&legacy, data.items),
                None => vec![UiAction::Closed],
            },
            Screen::Menu(s) => s.event(&legacy),
            Screen::Quick(s) => s.event(&legacy),
        };
        let child_sounds = self.take_screen_sounds();
        let actions = self.quest_lookup(actions, data);
        self.keep_wheel(&actions);
        self.record_event_sounds(child_sounds, &actions);
        if let Screen::Menu(m) = &self.screen {
            self.settings = m.settings.clone();
        }
        if actions.iter().any(|a| {
            matches!(
                a,
                UiAction::Closed | UiAction::QuitToTitle | UiAction::ExitGame | UiAction::Restart
            )
        }) {
            let ops = self.screen_ops();
            self.left_ops.extend(ops);
            self.screen = Screen::Hud;
        }
        actions
    }

    /// 快捷栏、准星、备料追踪 HUD 和当前界面。
    pub fn draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        self.draw_hud(data, player, self.size, !self.creative, out);
        self.draw_screen(data, player, machine, out);
    }
}

impl Screen {
    /// 自己不认背包键、由背包键代按 Esc 的窗口。
    fn esc_alias(&self) -> bool {
        matches!(
            self,
            Screen::Vault(_)
                | Screen::Drive(_)
                | Screen::Cabinet(_)
                | Screen::Pattern(_)
                | Screen::Providers(_)
                | Screen::Order(_)
                | Screen::Tank(_)
                | Screen::Site(_)
                | Screen::Disposal(_)
                | Screen::List(_)
                | Screen::Form(_)
                | Screen::Route(_)
                | Screen::Fleet(_)
                | Screen::Cartography(_)
        )
    }
}
