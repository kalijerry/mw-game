//! 页面的鼠标和键盘操作。

use super::body::Block;
use super::layout::{max_scroll, Layout};
use super::{Dialog, PackIntent, PageOutcome, ShaderPackPage, ShaderPackView, Tab, Target};
use crate::input::{Button, Key, UiEvent};
use crate::settings::picture::BUILTIN_PACK;
use crate::settings::Settings;
use crate::ui_audio::UiSound;

impl ShaderPackPage {
    pub(crate) fn event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        ev: &UiEvent,
        s: &mut Settings,
    ) -> PageOutcome {
        if matches!(ev, UiEvent::Move { .. }) {
            return PageOutcome::None;
        }
        let view = self.view(s);
        if self.dialog.is_some() {
            return self.dialog_event(size, pointer, ev, &view);
        }
        let g = self.layout(size, &view, s);
        if let Some(pack) = self.looking(&view, s) {
            if let Some(result) = self.field_event(&g, pointer, ev, &pack.key) {
                return result;
            }
        }
        match *ev {
            UiEvent::Key(Key::Escape) => {
                // 窄窗口里先从详情退回列表。
                if self.detail && g.list.is_none() {
                    self.run(Target::ListBack, &view, s)
                } else {
                    self.sounds.push(UiSound::Back);
                    PageOutcome::Back
                }
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let hit = g
                    .hits
                    .iter()
                    .find(|h| h.rect.contains(pointer.0, pointer.1));
                self.focus = None;
                match hit {
                    Some(h) if h.enabled => {
                        let out = self.run(h.target.clone(), &view, s);
                        if let Some(d) = self.dialog.as_mut() {
                            d.opened_at = Some(pointer);
                        }
                        out
                    }
                    Some(_) => {
                        self.sounds.push(UiSound::Denied);
                        PageOutcome::None
                    }
                    None => PageOutcome::None,
                }
            }
            UiEvent::Key(Key::Up | Key::Left) => self.step(&g, -1),
            UiEvent::Key(Key::Down | Key::Right | Key::Tab) => self.step(&g, 1),
            UiEvent::Key(Key::Enter) => {
                let focused = self.focus.clone();
                match g
                    .hits
                    .iter()
                    .find(|h| h.enabled && Some(&h.target) == focused.as_ref())
                {
                    Some(h) => self.run(h.target.clone(), &view, s),
                    None => PageOutcome::None,
                }
            }
            UiEvent::Scroll(delta) => {
                self.scroll(&g, pointer, delta.signum() * 3, &view);
                PageOutcome::None
            }
            _ => PageOutcome::None,
        }
    }

    /// 键盘焦点按“标题与列表、页签、正文按钮、底部按钮”前后移动。
    /// 正文里没露出来的按钮也轮得到，轮到时滚过去。
    fn step(&mut self, g: &Layout, by: isize) -> PageOutcome {
        let mut usable: Vec<(Target, Option<usize>)> = g
            .hits
            .iter()
            .filter(|h| {
                h.enabled
                    && (!in_body(&h.target)
                        || (g.side.is_some() && matches!(h.target, Target::Group(_))))
                    && !at_foot(&h.target)
            })
            .map(|h| (h.target.clone(), None))
            .collect();
        for (line, l) in g.lines.iter().enumerate() {
            if let Block::Field(f) = l {
                if f.enabled {
                    usable.push((
                        Target::Field(f.id.clone(), super::fields::Part::Value),
                        Some(line),
                    ))
                }
            }
            if let Block::Buttons(row) = l {
                let row = row.iter().filter(|b| b.enabled);
                usable.extend(row.map(|b| (b.target.clone(), Some(line))));
            }
        }
        usable.extend(
            g.hits
                .iter()
                .filter(|h| h.enabled && at_foot(&h.target))
                .map(|h| (h.target.clone(), None)),
        );
        let n = usable.len() as isize;
        if n == 0 {
            return PageOutcome::None;
        }
        let at = usable
            .iter()
            .position(|(t, _)| Some(t) == self.focus.as_ref());
        let next = at.map_or(0, |i| (i as isize + by).rem_euclid(n));
        let (target, line) = usable[next as usize].clone();
        self.focus = Some(target);
        if let Some(line) = line {
            if !g.placed.iter().any(|p| p.0 == line) {
                self.body_scroll = line.min(max_scroll(&g.lines, g.body));
            }
        }
        PageOutcome::None
    }

    fn scroll(&mut self, g: &Layout, at: (f32, f32), by: i32, view: &ShaderPackView) {
        if g.list.is_some_and(|l| l.contains(at.0, at.1)) {
            let max = view.packs.len().saturating_sub(g.rows.len()) as i32;
            self.list_scroll = (self.list_scroll as i32 + by).clamp(0, max) as usize;
        } else {
            let max = max_scroll(&g.lines, g.body) as i32;
            let first = g.placed.first().map_or(0, |p| p.0) as i32;
            self.body_scroll = (first + by).clamp(0, max) as usize;
        }
    }

    fn run(&mut self, target: Target, view: &ShaderPackView, s: &mut Settings) -> PageOutcome {
        self.note.clear();
        self.sounds.push(UiSound::Click);
        let Some(pack) = self.looking(view, s).map(|p| p.key.clone()) else {
            return match target {
                Target::Done => PageOutcome::Back,
                Target::Add => PageOutcome::Intent(PackIntent::Add),
                Target::Refresh => PageOutcome::Intent(PackIntent::Refresh),
                _ => PageOutcome::None,
            };
        };
        let intent = match target {
            Target::Done => return PageOutcome::Back,
            Target::Add => PackIntent::Add,
            Target::Refresh => PackIntent::Refresh,
            Target::Row(key) => {
                self.looking = Some(key);
                self.editor.group = 0;
                self.detail = true;
                self.body_scroll = 0;
                return PageOutcome::None;
            }
            Target::ListBack => {
                self.detail = false;
                return PageOutcome::None;
            }
            Target::Tab(tab) => {
                self.tab = tab;
                self.body_scroll = 0;
                return PageOutcome::None;
            }
            // 内置包总是可用，宿主没接上时也能切回去。
            Target::Use if pack == BUILTIN_PACK => {
                s.select_pack(BUILTIN_PACK);
                return PageOutcome::Changed;
            }
            Target::Use => PackIntent::Use(pack),
            Target::Unregister => PackIntent::Unregister(pack),
            Target::Locate => PackIntent::Locate(pack),
            Target::Recheck => PackIntent::Recheck(pack),
            Target::Revoke(file) => PackIntent::Revoke { pack, file },
            Target::RevokeAll => PackIntent::RevokeAll,
            Target::Group(i) => {
                self.editor.group = i;
                self.body_scroll = 0;
                return PageOutcome::None;
            }
            Target::Field(..) => return PageOutcome::None,
            Target::Config(action) => return self.config(pack, action),
            Target::Review(library) => {
                if let Some(l) = view.library(&pack, &library) {
                    self.tab = Tab::Native;
                    self.dialog = Some(Dialog {
                        digest: l.digest.clone(),
                        pack,
                        library,
                        focus: 0,
                        scroll: 0,
                        opened_at: None,
                        after: None,
                    });
                }
                return PageOutcome::None;
            }
        };
        PageOutcome::Intent(intent)
    }
}

fn in_body(t: &Target) -> bool {
    matches!(
        t,
        Target::Group(_)
            | Target::Field(..)
            | Target::Config(_)
            | Target::Review(_)
            | Target::Revoke(_)
            | Target::RevokeAll
    )
}

fn at_foot(t: &Target) -> bool {
    matches!(
        t,
        Target::Use | Target::Unregister | Target::Locate | Target::Recheck
    )
}
