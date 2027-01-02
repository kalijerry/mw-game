//! 局内浮窗与按键捕获，文本输入、菜单或失焦时不抢键。
use super::*;

impl Panel {
    fn press(&mut self, chord: &str, active: bool, first: bool) -> bool {
        if !first {
            return self.open || (active && (chord == PANEL || chord == self.binding));
        }
        if self.open {
            if mw_keymap::split_chord(chord).3 == "Escape" || chord == PANEL {
                self.capture = false;
                self.open = false;
                self.save();
            } else if self.capture && valid_key(chord) {
                self.binding = chord.to_owned();
                self.capture = false;
                self.dirty = true;
            }
            true
        } else if active && chord == PANEL {
            self.open = true;
            true
        } else if active && chord == self.binding {
            self.compare = !self.compare;
            true
        } else {
            false
        }
    }

    fn show(&mut self, ctx: &egui::Context, ms: f32) {
        if !self.open {
            return;
        }
        let mut shown = true;
        let old = self.options;
        egui::Window::new("远景质量  ·  Ctrl+F7")
            .open(&mut shown)
            .resizable(false)
            .collapsible(false)
            .vscroll(true)
            .show(ctx, |ui| {
                let p = &mut self.options;
                ui.horizontal(|ui| {
                    ui.checkbox(&mut p.enabled, "开启远景");
                    ui.label(format!("帧耗时 {ms:.1} 毫秒"));
                });
                ui.horizontal(|ui| {
                    for (index, label) in LEVELS.iter().enumerate() {
                        let preset = Options::preset(index);
                        if ui.selectable_label(*p == preset, *label).clicked() {
                            *p = preset;
                        }
                    }
                });
                ui.separator();
                let mut full = p.distance == 0;
                if ui.checkbox(&mut full, "延伸到地平线").changed() {
                    p.distance = if full { 0 } else { 16384 };
                }
                if !full {
                    ui.add(
                        egui::Slider::new(&mut p.distance, 512..=65536)
                            .logarithmic(true)
                            .text("最大视距"),
                    );
                }
                ui.add(egui::Slider::new(&mut p.fine, 0..=2048).text("全细节半径"));
                ui.add(egui::Slider::new(&mut p.trees, 0..=4096).text("树林距离"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut p.shadow, "日影");
                    ui.checkbox(&mut p.texture, "方块贴图");
                    ui.checkbox(&mut p.caves, "洞口（增加采样开销）");
                });
                ui.horizontal(|ui| {
                    ui.label("曲率");
                    for (v, name) in [(0, "平坦"), (1, "正向"), (-1, "反向")] {
                        ui.selectable_value(&mut p.bend, v, name);
                    }
                });
                ui.add(egui::Slider::new(&mut p.overscan, 0..=60).text("视锥外扩 %"));
                ui.add(egui::Slider::new(&mut p.speed, 10..=300).text("高速节流（格/秒）"));
                ui.separator();
                if old != *p {
                    self.compare = false;
                    self.dirty = true;
                }
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.capture {
                            "请按新键".into()
                        } else {
                            format!("对照键  {}", self.binding)
                        })
                        .clicked()
                    {
                        self.capture = !self.capture;
                    }
                    if ui.button("切换 A/B").clicked() {
                        self.compare = !self.compare;
                    }
                    ui.label(if p.enabled ^ self.compare {
                        "当前开启"
                    } else {
                        "当前关闭"
                    });
                });
                ui.label("Esc 返回游戏并保存设置，对照状态仅本局有效");
                if self.failed {
                    ui.label("设置未能写入，请检查数据目录");
                }
            });
        if !shown {
            self.open = false;
            self.capture = false;
        }
        if !self.open || (self.dirty && !self.failed && !ctx.input(|i| i.pointer.any_down())) {
            self.save();
        }
    }
}

pub(crate) fn key(
    overlay: &mut crate::overlay::Overlay,
    chord: &str,
    active: bool,
    first: bool,
) -> bool {
    let used = PANEL_STATE.with_borrow_mut(|s| s.press(chord, active, first));
    if used {
        // 窗口已将同一按键排入界面队列。关闭面板的 Esc 也不能再打开暂停菜单。
        overlay.swallow_keys();
    }
    used
}

pub(crate) fn open() -> bool {
    PANEL_STATE.with_borrow(|s| s.open)
}

pub(crate) fn draw(ctx: &egui::Context, ms: f32) {
    PANEL_STATE.with_borrow_mut(|s| s.show(ctx, ms));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn consumed_keys_stop_at_the_panel_even_on_close() {
        let previous = PANEL_STATE.replace(Panel::decode(&json!({"compare":"KeyE"})));
        let mut overlay = crate::overlay::Overlay::new(None);
        assert!(key(&mut overlay, PANEL, true, true));
        assert!(open() && overlay.take_swallow());
        assert!(key(&mut overlay, "KeyK", false, true));
        assert!(overlay.take_swallow());
        assert!(key(&mut overlay, "Escape", false, true));
        assert!(!open() && overlay.take_swallow());
        assert!(!key(&mut overlay, "Escape", true, true));
        assert!(!overlay.take_swallow());
        assert!(key(&mut overlay, "KeyE", true, true));
        assert!(overlay.take_swallow() && !current().enabled);
        PANEL_STATE.set(previous);
    }

    #[test]
    fn next_session_restarts_from_the_saved_quality_and_binding() {
        let config = json!({"enabled":false,"distance":2048,"compare":"KeyE"});
        let previous = PANEL_STATE.replace(Panel::decode(&config));
        let mut overlay = crate::overlay::Overlay::new(None);
        assert!(key(&mut overlay, "KeyE", true, true));
        assert!(current().enabled);
        assert!(key(&mut overlay, PANEL, true, true));
        new_session();
        assert!(!open());
        assert_eq!(current(), Panel::decode(&config).options);
        assert!(key(&mut overlay, "KeyE", true, true));
        assert!(current().enabled);
        PANEL_STATE.set(previous);
    }

    #[test]
    fn modal_focus_and_comparison() {
        let mut s = Panel::decode(&Value::Null);
        assert!(!s.press(PANEL, false, true));
        assert!(!s.press(COMPARE, false, true));
        assert!(s.press(PANEL, true, true));
        let ctx = egui::Context::default();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| s.show(ui.ctx(), 16.));
        assert!(s.open && s.press("KeyW", false, true));
        s.capture = true;
        assert!(s.press("Ctrl+KeyL", false, true));
        assert_eq!(Panel::decode(&s.encode()).binding, "Ctrl+KeyL");
        s.dirty = false;
        assert!(s.press("Escape", false, true));
        assert!(!s.open);
        assert!(s.press("Ctrl+KeyL", true, true));
        assert!(s.press("Ctrl+KeyL", true, false));
        assert!(s.compare);
        assert!(s.press("Ctrl+KeyL", true, true));
        assert!(!s.compare);
        assert!(s.press("Ctrl+KeyL", true, true));
        assert!(s.press(PANEL, true, true));
        s.new_session();
        assert!(!s.open && !s.compare && !s.capture);
        assert_eq!(s.binding, "Ctrl+KeyL");
    }
}
