//! 手持请求器页：绑定状态徽标、中英文全表模糊搜索与快捷下单，不提交模块编辑。

use super::*;
use crate::console_frame::{draw_console_button, draw_icon_badge};
use crate::draw::{Align, DrawList, FontStyle, IconKind};
use crate::i18n::tr;
use crate::measure::FallbackMeasure;
use crate::theme::{PAD, SLOT_GAP, SLOT_SIZE};
use crate::tokens::{Breakpoint, FONT_CAPTION, FONT_MICRO};
use crate::widgets::controls::search_field;
use crate::widgets::ButtonVariant;

const KEY_MAX: usize = 46;

pub(super) struct Order {
    pub(super) bound: bool,
    pub(super) typed: String,
}

impl RouteScreen {
    /// 在已绑定的台上选择物品下单。在另一台上只提供重新绑定。
    pub fn show_order(&mut self, bound: bool) {
        self.order = Some(Order {
            bound,
            typed: String::new(),
        });
        self.amount = 1;
        self.pick = None;
        self.picker.reset_scroll();
        self.rect.h = if bound {
            (self.param_y() - self.rect.y
                + 30.0
                + self.vis_cand_rows() as f32 * (SLOT_SIZE + SLOT_GAP)
                + 34.0
                + PAD)
                .min((self.size.1 - 12.0).max(200.0))
        } else {
            118.0 + PAD
        };
        self.rect.y = ((self.size.1 - self.rect.h) * 0.5).floor().max(0.0);
    }

    /// 绑定下单页或调度节点搜索框获得焦点时接收键盘文字输入。
    pub fn typing(&self) -> bool {
        self.order.as_ref().is_some_and(|o| o.bound)
            || (self.order.is_none() && self.picker.focused)
    }

    /// 解析当前下单目标登记键：优先已选格、纯 ASCII 键名，其次取模糊匹配首位。
    fn resolved_order_key(&self, reg: Option<&ItemRegistry>) -> Option<String> {
        let order = self.order.as_ref()?;
        if !order.bound {
            return None;
        }
        if let Some(key) = self.key() {
            return (1..=KEY_MAX).contains(&key.len()).then(|| key.to_owned());
        }
        let typed = order.typed.trim();
        if typed.is_empty() {
            return None;
        }
        if typed.is_ascii() {
            return (typed.len() <= KEY_MAX).then(|| typed.to_owned());
        }
        self.matched_items(reg)
            .into_iter()
            .next()
            .map(|(_, k)| k)
            .filter(|k| (1..=KEY_MAX).contains(&k.len()))
    }

    fn send_order(&mut self, reg: Option<&ItemRegistry>) -> Vec<UiAction> {
        let Some(order) = &self.order else {
            return vec![];
        };
        let command = if !order.bound {
            "remote:bind".to_owned()
        } else if let Some(key) = self.resolved_order_key(reg) {
            format!("remote:order:{key}:{}", self.amount)
        } else {
            self.sounds.push(UiSound::Denied);
            return vec![];
        };
        self.sounds.push(UiSound::Click);
        vec![
            UiAction::ApplyRoute(RouteChoice {
                lines: vec![command],
            }),
            UiAction::Closed,
        ]
    }

    pub(super) fn order_event(
        &mut self,
        ev: &UiEvent,
        reg: Option<&ItemRegistry>,
    ) -> Vec<UiAction> {
        let bound = self.order.as_ref().is_some_and(|o| o.bound);
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Key(Key::Enter) if bound => return self.send_order(reg),
            UiEvent::Key(Key::Backspace) if bound => {
                self.pick = None;
                self.order.as_mut().unwrap().typed.pop();
                self.picker.reset_scroll();
            }
            UiEvent::Char(c)
                if bound
                    && (c.is_ascii_alphanumeric()
                        || c == '_'
                        || (!c.is_ascii() && !c.is_control())) =>
            {
                let key = &mut self.order.as_mut().unwrap().typed;
                if self.pick.take().is_some() {
                    key.clear();
                }
                if key.len() + c.len_utf8() <= KEY_MAX {
                    key.push(if c.is_ascii() {
                        c.to_ascii_lowercase()
                    } else {
                        c
                    });
                    self.picker.reset_scroll();
                }
            }
            UiEvent::Scroll(d) if bound => {
                let total = self.matched_items(reg).len();
                self.picker.scroll(d, total, COLS, self.vis_cand_rows());
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.order_click(bound, reg),
            _ => {}
        }
        vec![]
    }

    fn order_click(&mut self, bound: bool, reg: Option<&ItemRegistry>) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if self.bottom_btns().1.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return vec![UiAction::Closed];
        }
        if self.bottom_btns().0.contains(x, y) {
            return self.send_order(reg);
        }
        if !bound {
            return vec![];
        }
        if let Some(i) = self.step_btns().iter().position(|r| r.contains(x, y)) {
            let next = (i64::from(self.amount) + STEPS[i]).clamp(1, 9999) as u32;
            self.sounds.push(if next == self.amount {
                UiSound::Denied
            } else {
                UiSound::Click
            });
            self.amount = next;
        } else {
            let matched = self.matched_items(reg);
            let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
            if let Some(pos) = self
                .cand_cells_for(vis.len())
                .iter()
                .position(|r| r.contains(x, y))
            {
                let item = vis[pos].clone();
                self.order.as_mut().unwrap().typed.clone_from(&item.1);
                self.pick = Some(item);
                self.sounds.push(UiSound::Click);
            }
        }
        vec![]
    }

    pub(super) fn draw_order(
        &self,
        out: &mut DrawList,
        order: &Order,
        matched: usize,
        total: usize,
    ) {
        let tokens = out.look.tokens();
        let (apply, cancel) = self.bottom_btns();
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let (badge_key, badge_icon, badge_sem) = if order.bound {
            (
                "ui.route.order.state_bound",
                IconKind::Check,
                tokens.func_logistics,
            )
        } else {
            (
                "ui.route.order.state_unbound",
                IconKind::Warn,
                tokens.func_power,
            )
        };
        draw_icon_badge(
            out,
            Rect::new(
                self.rect.right() - PAD - 78.0,
                self.rect.y + 4.0,
                78.0,
                17.0,
            ),
            Some(badge_icon),
            &tr(badge_key),
            badge_sem,
            false,
        );
        let (hint, action) = if order.bound {
            ("ui.route.order.hint", "ui.route.order.send")
        } else {
            ("ui.route.order.confirm", "ui.route.order.bind")
        };
        let (x, y) = (self.rect.x + PAD, self.rect.y + 32.0);
        out.styled_text(
            x,
            y,
            tr(hint),
            FONT_CAPTION,
            FontStyle::Regular,
            Some((self.rect.w - 2.0 * PAD).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        out.styled_text(
            x,
            y + ROW_H,
            tr("ui.route.order.zone"),
            FONT_MICRO,
            FontStyle::Regular,
            Some((self.rect.w - 2.0 * PAD).max(40.0)),
            tokens.text_secondary,
            Align::Left,
        );
        if order.bound {
            let r = Rect::new(x, y + ROW_H * 2.0, self.rect.w - 2.0 * PAD, ROW_H + 4.0);
            let bp = Breakpoint::from_size(self.rect.w.max(720.0), 720.0);
            let placeholder = tr("ui.widget.picker.search");
            search_field(
                out,
                r,
                &order.typed,
                &placeholder,
                true,
                hover(r),
                &FallbackMeasure,
                bp,
            );
            let cx = if order.typed.is_empty() {
                r.right() - 6.0
            } else {
                r.right() - 24.0
            };
            out.styled_text(
                cx,
                r.y + 5.0,
                format!("{matched}/{total}"),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                None,
                tokens.text_secondary,
                Align::Right,
            );
        }
        let can_send = !order.bound
            || (1..=KEY_MAX).contains(&order.typed.len())
            || (!order.typed.trim().is_empty() && matched > 0);
        draw_console_button(
            out,
            apply,
            &tr(action),
            ButtonVariant::Primary,
            Some(if order.bound {
                IconKind::Logistics
            } else {
                IconKind::Check
            }),
            hover(apply),
            can_send,
        );
        draw_console_button(
            out,
            cancel,
            &tr("ui.label.cancel"),
            ButtonVariant::Secondary,
            Some(IconKind::Close),
            hover(cancel),
            true,
        );
    }
}
