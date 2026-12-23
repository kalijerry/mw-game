//! 台架辅助：窗口鼠标/键盘交互与服务端真值查询。

use super::*;
use mw_ui::draw::Align;
use mw_ui::{DrawCmd, DrawList, Screen};

impl Rig {
    pub fn aim(&mut self, rel: [f32; 3]) {
        let [x, y, z] = self.origin;
        let point = Vec3::new(x as f32, y as f32, z as f32) + Vec3::from_array(rel);
        for _ in 0..4 {
            let player = self.game.player();
            let to = point - self.eye;
            let yaw = to.x.atan2(-to.z);
            let pitch = to.y.atan2(to.x.hypot(to.z));
            let turn = std::f32::consts::TAU;
            let dyaw = (yaw - player.look.yaw + turn / 2.0).rem_euclid(turn) - turn / 2.0;
            let delta = Vec2::new(dyaw, player.look.pitch - pitch) / player.cfg.sensitivity;
            self.frame(FrameInput {
                mouse_delta: delta,
                ..Default::default()
            });
        }
    }

    pub fn right_click(&mut self) {
        self.frame(FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        });
        self.frame(FrameInput::default());
    }

    pub fn use_block(&mut self, rel: [i32; 3]) {
        self.aim(rel.map(|v| v as f32 + 0.5));
        self.right_click();
    }

    pub fn click_pos(&mut self, pos: egui::Pos2) {
        self.events.push(egui::Event::PointerMoved(pos));
        self.frame(FrameInput::default());
        for pressed in [true, false] {
            self.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            self.frame(FrameInput::default());
        }
    }

    pub fn shift_click_pos(&mut self, pos: egui::Pos2) {
        let shift = egui::Modifiers {
            shift: true,
            ..Default::default()
        };
        self.events.push(egui::Event::PointerMoved(pos));
        self.frame(FrameInput::default());
        for pressed in [true, false] {
            self.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: shift,
            });
            self.frame(FrameInput::default());
        }
    }

    pub fn press_key(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            self.frame(FrameInput::default());
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.events.push(egui::Event::Text(text.to_owned()));
        self.frame(FrameInput::default());
    }

    pub fn close_window(&mut self) {
        self.press_key(egui::Key::Escape);
        self.until("关窗", |r| matches!(r.vui.ui.ui.screen, Screen::Hud));
    }

    pub fn draw_list(&self) -> DrawList {
        let mut list = DrawList::default();
        let data = mw_ui::Data {
            items: self.game.items(),
            recipes: self.game.recipes(),
        };
        self.vui
            .ui
            .ui
            .draw(&data, self.vui.ui.player(), None, &mut list);
        list
    }

    pub fn click_ui_text(&mut self, text: &str) {
        let k = self.vui.ui.scale();
        let list = self.draw_list();
        let found = list.cmds.iter().find_map(|cmd| match cmd {
            DrawCmd::Text {
                x,
                y,
                text: t,
                size,
                align,
                ..
            } if t == text => {
                let cx = match align {
                    Align::Center => *x,
                    Align::Left => *x + 12.0,
                    Align::Right => *x - 12.0,
                };
                Some(egui::pos2(cx * k, (*y + size * 0.5) * k))
            }
            _ => None,
        });
        let pos = found.unwrap_or_else(|| panic!("界面上找不到文字：{text}"));
        self.click_pos(pos);
    }

    pub fn click_ui_item_last(&mut self, key: &str) {
        let k = self.vui.ui.scale();
        let id = self.game.items().id(key).expect(key);
        let list = self.draw_list();
        let rect = list
            .cmds
            .iter()
            .rev()
            .find_map(|cmd| match cmd {
                DrawCmd::Item { rect, item, .. } if *item == id => Some(*rect),
                _ => None,
            })
            .unwrap_or_else(|| panic!("界面上找不到物品图标：{key}"));
        self.click_pos(egui::pos2(
            (rect.x + rect.w / 2.0) * k,
            (rect.y + rect.h / 2.0) * k,
        ));
    }

    pub fn has_egui_text(&self, needle: &str) -> bool {
        self.shapes.iter().any(|cs| match &cs.shape {
            egui::epaint::Shape::Text(t) => t.galley.job.text.contains(needle),
            _ => false,
        })
    }

    pub fn find_egui_text(&self, text: &str) -> egui::Pos2 {
        self.shapes
            .iter()
            .find_map(|cs| match &cs.shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text == text => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("弹窗上找不到文字：{text}"))
    }

    pub fn click_egui_text(&mut self, text: &str) {
        let pos = self.find_egui_text(text);
        self.click_pos(pos);
    }

    /// 等服务端机器命令全部落定后再推进几拍。
    pub fn settle_all(&mut self) {
        self.until("命令落定", |r| r.inv.settled());
        self.beats(4);
    }

    /// 直接查服务端机器/储罐/管件窗口字节（核对真值）。
    pub fn server_machine(&mut self, rel: [i32; 3]) -> Option<Vec<u8>> {
        let pos = self.at(rel);
        self.session.query_machine([pos.x, pos.y, pos.z]);
        let deadline = Instant::now() + PATIENCE;
        loop {
            for ev in self.session.poll_events() {
                let open = self.vui.open_box_pos();
                match apply_world(&mut self.game, &self.session, ev, open) {
                    Applied::Left(SessionEvent::MachineContents { pos: at, data, .. })
                        if at == [pos.x, pos.y, pos.z] =>
                    {
                        return data;
                    }
                    Applied::Left(ev) => {
                        Wire {
                            session: &self.session,
                            vui: &mut self.vui,
                            game: &mut self.game,
                            inv: &mut self.inv,
                            notices: &mut self.notices,
                        }
                        .handle(ev);
                    }
                    _ => {}
                }
            }
            assert!(Instant::now() < deadline, "查询机器超时");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// 直接查服务端箱子里的物品数量（核对真值）。
    pub fn server_chest_count(&mut self, rel: [i32; 3], key: &str) -> u32 {
        let pos = self.at(rel);
        self.session.query_chest([pos.x, pos.y, pos.z]);
        let deadline = Instant::now() + PATIENCE;
        let data = 'poll: loop {
            for ev in self.session.poll_events() {
                let open = self.vui.open_box_pos();
                match apply_world(&mut self.game, &self.session, ev, open) {
                    Applied::Left(SessionEvent::ChestContents { pos: at, data, .. })
                        if at == [pos.x, pos.y, pos.z] =>
                    {
                        break 'poll data;
                    }
                    Applied::Left(ev) => {
                        Wire {
                            session: &self.session,
                            vui: &mut self.vui,
                            game: &mut self.game,
                            inv: &mut self.inv,
                            notices: &mut self.notices,
                        }
                        .handle(ev);
                    }
                    _ => {}
                }
            }
            assert!(Instant::now() < deadline, "查询箱子超时");
            std::thread::sleep(Duration::from_millis(5));
        };
        let Some(data) = data else { return 0 };
        let (_, inner) = mw_play::LockWindow::window(&data).unwrap();
        self.game.install_looked_box(pos, inner);
        let id = self.game.items().id(key).unwrap().0;
        self.game
            .chest_at(pos)
            .map_or(0, |c| c.read().unwrap().count_of(id))
    }
}
