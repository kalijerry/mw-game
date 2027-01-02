//! 字段绘制、滑轨命中和方向键调节。拖动时仅预览位置，松开后通知宿主一次。

use super::body::{Block, Tone};
use super::draw::text;
use super::layout::{Hit, Layout};
use super::{ConfigAction, PageOutcome, Parameter, ShaderPackPage, Target};
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::tokens::{FONT_BODY, FONT_CAPTION};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Less,
    Value,
    More,
    Choice(u16),
}

fn expanded(r: Rect, f: &Parameter) -> bool {
    !f.choices.is_empty() && r.w >= 96.0 + f.choices.len() as f32 * 74.0
}
fn controls(r: Rect, f: &Parameter) -> Rect {
    let w = if expanded(r, f) {
        r.w - 96.0
    } else if f.toggle {
        r.w.min(90.0)
    } else {
        (r.w * 0.52).clamp(110.0, 260.0)
    };
    Rect::new(r.right() - w, r.y + 3.0, w, r.h - 6.0)
}

pub(super) fn hits(f: &Parameter, r: Rect, out: &mut Vec<Hit>) {
    let c = controls(r, f);
    let mut add = |part, rect, enabled| {
        out.push(Hit {
            target: Target::Field(f.id.clone(), part),
            rect,
            enabled: f.enabled && enabled,
        })
    };
    if expanded(r, f) {
        for (i, rect) in super::layout::split(c, f.choices.len()).enumerate() {
            add(Part::Choice(i as u16), rect, true);
        }
    } else if f.toggle {
        add(Part::Value, c, true);
    } else {
        add(Part::Less, Rect::new(c.x, c.y, 24.0, c.h), f.tick > 0);
        add(
            Part::Value,
            Rect::new(c.x + 28.0, c.y, c.w - 56.0, c.h),
            true,
        );
        add(
            Part::More,
            Rect::new(c.right() - 24.0, c.y, 24.0, c.h),
            f.tick < f.last,
        );
    }
}

pub(super) fn draw(out: &mut DrawList, r: Rect, f: &Parameter) {
    let c = controls(r, f);
    let w = c.x - r.x - 4.0;
    let tone = if f.enabled { Tone::Normal } else { Tone::Muted };
    text(
        out,
        Rect::new(r.x, r.y + 8.0, w, 18.0),
        &f.label,
        if w < 145.0 { FONT_CAPTION } else { FONT_BODY },
        tone,
    );
    out.fill(
        Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0),
        out.look.tokens().border_subtle,
    );
}

fn field<'a>(g: &'a Layout, id: &str) -> Option<&'a Parameter> {
    g.lines.iter().find_map(|l| match l {
        Block::Field(f) if f.id == id => Some(f),
        _ => None,
    })
}

pub(super) fn label(g: &Layout, id: &str, part: Part) -> String {
    match part {
        Part::Choice(i) => field(g, id)
            .and_then(|f| f.choices.get(i as usize))
            .cloned()
            .unwrap_or_default(),
        Part::Less => "−".into(),
        Part::More => "+".into(),
        Part::Value => field(g, id).map(|f| f.display.clone()).unwrap_or_default(),
    }
}

pub(super) fn draw_choice(
    out: &mut DrawList,
    g: &Layout,
    h: &Hit,
    focus: &Option<Target>,
    hover: bool,
    reduced: bool,
) -> bool {
    use crate::widgets::ButtonVariant;
    let Some((active, focused)) = choice(g, h, focus) else {
        return false;
    };
    let Target::Field(id, part) = &h.target else {
        return false;
    };
    let variant = if active {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Secondary
    };
    super::draw::button(
        out,
        h.rect,
        &label(g, id, *part),
        variant,
        (hover, focused, h.enabled),
        reduced,
    );
    true
}

fn choice(g: &Layout, h: &Hit, focus: &Option<Target>) -> Option<(bool, bool)> {
    let Target::Field(id, Part::Choice(i)) = &h.target else {
        return None;
    };
    let active = field(g, id)?.tick == *i;
    Some((
        active,
        active && focus.as_ref() == Some(&Target::Field(id.clone(), Part::Value)),
    ))
}

pub(super) fn toggle(
    out: &mut DrawList,
    g: &Layout,
    h: &Hit,
    (hover, focused, enabled): (bool, bool, bool),
    reduced: bool,
) -> bool {
    use crate::widgets::{draw_toggle, ToggleState, TOGGLE_HEIGHT, TOGGLE_WIDTH};
    let Target::Field(id, Part::Value) = &h.target else {
        return false;
    };
    let Some(f) = field(g, id).filter(|f| f.toggle) else {
        return false;
    };
    let mut state = ToggleState::new(f.tick > 0);
    state.hover = hover && enabled;
    state.focused = focused;
    state.enabled = enabled;
    let c = h.rect;
    let r = Rect::new(
        c.right() - TOGGLE_WIDTH - 2.0,
        c.y + (c.h - TOGGLE_HEIGHT) * 0.5,
        TOGGLE_WIDTH,
        TOGGLE_HEIGHT,
    );
    text(
        out,
        Rect::new(c.x + 7.0, c.y + 5.0, c.w - TOGGLE_WIDTH - 10.0, 18.0),
        &f.display,
        FONT_BODY,
        if enabled { Tone::Normal } else { Tone::Muted },
    );
    draw_toggle(out, r, &state, reduced);
    true
}

fn tick(x: f32, r: Rect, last: u16) -> u16 {
    (((x - r.x) / r.w).clamp(0.0, 1.0) * last as f32).round() as u16
}

impl ShaderPackPage {
    pub(super) fn track(&self, out: &mut DrawList, g: &Layout, h: &Hit, x: f32) {
        let Target::Field(id, Part::Value) = &h.target else {
            return;
        };
        let Some(f) = field(g, id) else { return };
        if f.toggle || f.last == 0 {
            return;
        }
        let r = h.rect;
        let t = match self.editor.pressed.as_ref() {
            Some((key, ..)) if key == id => tick(x, r, f.last),
            _ => f.tick,
        };
        let rail = Rect::new(r.x, r.bottom() - 2.0, r.w * t as f32 / f.last as f32, 2.0);
        out.fill(rail, out.look.tokens().accent_primary.fg);
    }

    pub(super) fn field_event(
        &mut self,
        g: &Layout,
        p: (f32, f32),
        ev: &UiEvent,
        pack: &str,
    ) -> Option<PageOutcome> {
        let (id, part) = match *ev {
            UiEvent::Release {
                button: Button::Left,
            } => {
                let (field, r, last) = self.editor.pressed.take()?;
                return Some(self.config(
                    pack.into(),
                    ConfigAction::Set {
                        field,
                        tick: tick(p.0, r, last),
                    },
                ));
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                self.editor.pressed = None;
                self.editor.pointer = Some(p);
                let hit = g
                    .hits
                    .iter()
                    .find(|h| h.enabled && h.rect.contains(p.0, p.1))?;
                let Target::Field(id, part) = &hit.target else {
                    return None;
                };
                let f = field(g, id)?;
                self.focus = Some(Target::Field(id.clone(), Part::Value));
                if !f.toggle && *part == Part::Value {
                    self.editor.pressed = Some((id.clone(), hit.rect, f.last));
                    return Some(PageOutcome::None);
                }
                (id.clone(), *part)
            }
            UiEvent::Key(key @ (Key::Left | Key::Right | Key::Enter)) => {
                self.editor.pointer = None;
                let Target::Field(id, _) = self.focus.as_ref()? else {
                    return None;
                };
                let part = if key == Key::Left {
                    Part::Less
                } else {
                    Part::More
                };
                (id.clone(), part)
            }
            UiEvent::Key(_) | UiEvent::Scroll(_) => {
                self.editor.pressed = None;
                return None;
            }
            _ => return None,
        };
        let f = field(g, &id)?;
        if !f.enabled {
            return Some(PageOutcome::None);
        }
        let next = match part {
            _ if f.toggle && matches!(ev, UiEvent::Key(Key::Enter) | UiEvent::Press { .. }) => {
                1 - f.tick.min(1)
            }
            Part::Choice(i) => i,
            Part::Less => f.tick.saturating_sub(1),
            _ => f.tick.saturating_add(1).min(f.last),
        };
        if next == f.tick {
            return Some(PageOutcome::None);
        }
        self.sounds.push(crate::ui_audio::UiSound::Click);
        Some(self.config(
            pack.into(),
            ConfigAction::Set {
                field: id,
                tick: next,
            },
        ))
    }
}
