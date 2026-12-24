//! F3+I 钉住准星指着的方块、生物或掉落物：离开视线也一直显示它的全部状态，刚变过的行标黄。
//! 停住时间（F3+H）再走一步（F3+N），就能看出这一步改了哪几行、原来是什么。
//! 联机/本机权威服模式下同时查询改动来源与敌怪血量/冷却/目标，并送进调试器 `mw-diag/1`。

mod target;

use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use super::Overlay;
use egui::{Painter, Pos2, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_net::optrace::history::HistoryTarget;
use mw_play::{AimTarget, VoxelGame};
use mw_player::{CellVec, Hit};
use mw_ui::i18n::{tr, tr_args};

/// 变过的行标黄多久，游戏毫秒。时间停住时不会过期，走一步就只剩这一步变的行。
const FRESH_MS: u64 = 50;
/// 权威服务端检查快照的刷新间隔，游戏毫秒。
const INSPECT_EVERY_MS: u64 = 500;
/// 面板里最多显示最近几条改动来源。
const SHOW_HISTORY: usize = 5;

/// 一行状态，以及它上一次变化的时刻和变化前的文字。
#[derive(Clone, Debug, PartialEq)]
struct Row {
    text: String,
    changed: Option<(u64, String)>,
}

#[derive(Default)]
pub struct Pin {
    wanted: bool,
    target: Option<AimTarget>,
    now_ms: u64,
    last_ask_ms: Option<u64>,
    rows: Vec<Row>,
}

impl Pin {
    /// 下一帧钉住准星指着的对象；已经钉着它，或准星什么也没指着，就松开。
    pub fn toggle(&mut self) {
        self.wanted = true;
    }

    /// 若当前钉住的是方块，返回其坐标（供世界线框渲染使用）。
    pub fn cell(&self) -> Option<CellVec> {
        match self.target {
            Some(AimTarget::Block(cell)) => Some(cell),
            _ => None,
        }
    }

    fn retarget(&mut self, next: Option<AimTarget>) {
        self.target = next.filter(|&t| self.target != Some(t));
        self.rows.clear();
        self.last_ask_ms = None;
        if self.target.is_none() {
            crate::probe::set_inspect(None);
        }
    }

    /// 兼容旧调用与纯单机测试：不连权威服务端。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn update(&mut self, game: &mut VoxelGame, hit: Option<Hit>) {
        self.update_with_net(game, hit, None);
    }

    /// 每帧刷新一次。没钉东西时什么都不读。
    pub fn update_with_net(
        &mut self,
        game: &mut VoxelGame,
        hit: Option<Hit>,
        net: Option<&mw_net::NetSession>,
    ) {
        if std::mem::take(&mut self.wanted) {
            let aim = game.aim_target(hit);
            self.retarget(aim);
            if self.target.is_none() {
                if let Some(net) = net {
                    net.clear_inspect();
                }
            }
        }
        let Some(tgt) = self.target else {
            return;
        };
        let now_ms = game.global_time_ms();
        let mut lines = read_local(game, tgt);
        if let Some(net) = net {
            let ht = target::to_history_target(tgt);
            let due = self
                .last_ask_ms
                .is_none_or(|last| now_ms.saturating_sub(last) >= INSPECT_EVERY_MS);
            if due {
                self.last_ask_ms = Some(now_ms);
                net.request_inspect(ht);
            }
            let view = net.inspect_view();
            if view.requested == Some(ht) {
                if let Some(snap) = view.snapshot {
                    append_authority_lines(&snap, &mut lines);
                    crate::probe::set_inspect(Some(snap));
                } else if view.denied {
                    lines.push(tr("desk.pin.no_auth"));
                    crate::probe::set_inspect(None);
                }
            }
        }
        self.observe(now_ms, lines);
    }

    /// 收下这一刻的各行，和上一次比。行会增减，所以按内容和名目配对，不按位置。
    fn observe(&mut self, now_ms: u64, texts: Vec<String>) {
        let mut old: Vec<_> = self.rows.drain(..).map(Some).collect();
        let first = old.is_empty();
        self.now_ms = now_ms;
        let same: Vec<_> = texts
            .iter()
            .map(|t| take(&mut old, |row| row.text == *t))
            .collect();
        let names: Vec<_> = texts.iter().map(|t| name(t).to_owned()).collect();
        for (i, (text, same)) in texts.into_iter().zip(same).enumerate() {
            let changed = if let Some(row) = same {
                row.changed
            } else {
                let before = take(&mut old, |row| name(&row.text) == names[i]).or_else(|| {
                    let row = old.get_mut(i)?;
                    row.take_if(|r| !names.iter().any(|n| n == name(&r.text)))
                });
                (!first).then(|| (now_ms, before.map_or_else(String::new, |r| r.text)))
            };
            self.rows.push(Row { text, changed });
        }
    }

    /// 这一行刚变过时，给出变化前的文字。
    fn fresh<'a>(&self, row: &'a Row) -> Option<&'a str> {
        let (at, before) = row.changed.as_ref()?;
        (self.now_ms.saturating_sub(*at) < FRESH_MS).then_some(before.as_str())
    }
}

fn append_authority_lines(
    snap: &mw_net::optrace::history::InspectSnapshot,
    lines: &mut Vec<String>,
) {
    if let Some(m) = &snap.mob {
        lines.extend(target::format_mob_lines(m));
    }
    if let Some(d) = &snap.drop {
        lines.extend(target::format_drop_lines(d));
    }
    if !snap.history.is_empty() {
        lines.push(tr("desk.pin.history_head"));
        for rec in snap.history.iter().take(SHOW_HISTORY) {
            lines.push(target::format_history_line(rec));
        }
    } else if matches!(snap.target, HistoryTarget::Block(_)) {
        lines.push(tr("desk.pin.history_empty"));
    }
}

fn name(text: &str) -> &str {
    text.split([' ', ':', '：']).next().unwrap_or(text)
}

fn take(old: &mut [Option<Row>], fits: impl Fn(&Row) -> bool) -> Option<Row> {
    old.iter_mut().find_map(|row| row.take_if(|r| fits(r)))
}

fn read_local(game: &mut VoxelGame, tgt: AimTarget) -> Vec<String> {
    match tgt {
        AimTarget::Block(cell) => {
            let hit = Hit {
                cell,
                normal: CellVec::Y,
                distance: 0.,
            };
            let Some(info) = game.look_info(Some(hit), true) else {
                return vec![tr("desk.pin.unloaded")];
            };
            #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
            let mut lines = info.lines;
            #[cfg(feature = "factory")]
            for m in game.pipe_cargo() {
                if m.cell == cell.to_array() {
                    let count = m.count.to_string();
                    let percent = (m.permille / 10).to_string();
                    let args = [("n", count.as_str()), ("at", &percent)];
                    lines.push(tr_args("desk.pin.cargo", &args));
                }
            }
            lines
        }
        AimTarget::Actor(id) => game
            .look_actor_by_id(id)
            .map_or_else(|| vec![tr("desk.pin.gone")], |info| info.lines),
        AimTarget::Drop(id) => game
            .look_drop_by_id(id)
            .map_or_else(|| vec![tr("desk.pin.gone")], |info| info.lines),
    }
}

impl Overlay {
    /// 开发者面板：F6 探针、中间画面的说明和钉住的目标（全部经 `Stage` 防撞）。
    pub(super) fn draw_tools(&self, p: &Painter, stage: &mut Stage, pal: &HudPalette) {
        self.draw_alert_hint(p, stage, pal);
        if self.probe_panel {
            self.draw_probe(p, stage, pal);
        }
        self.draw_peek(p, stage, pal);
        let Some(tgt) = self.pin.target else {
            return;
        };
        let screen = from_layout(stage.screen());
        let head = target::head_text(tgt);
        let mut lines: Vec<(String, bool)> = Vec::with_capacity(self.pin.rows.len());
        for row in &self.pin.rows {
            match self.pin.fresh(row) {
                None => lines.push((row.text.clone(), false)),
                Some(before) => {
                    let args = [("now", row.text.as_str()), ("before", before)];
                    let held = self.time_hold.held() && !before.is_empty();
                    let text = if held {
                        tr_args("desk.pin.changed", &args)
                    } else {
                        row.text.clone()
                    };
                    lines.push((text, true));
                }
            }
        }
        let pad_x = 9.0;
        let pad_y = 6.0;
        let gh = p.layout_no_wrap(head, semibold_font(p.ctx(), 12.0), pal.process);
        let mut content_w = gh.size().x;
        let mut h = pad_y * 2.0 + gh.size().y + 5.0;
        let mut galleys = Vec::with_capacity(lines.len());
        for (txt, changed) in lines {
            let color = if changed { pal.power } else { pal.text_primary };
            let g = p.layout_no_wrap(txt, mono_font(11.5), color);
            content_w = content_w.max(g.size().x);
            h += g.size().y + 2.5;
            galleys.push((g, color));
        }
        let want = Rect::from_min_size(
            Pos2::new(12.0, screen.top() + screen.height() * 0.42),
            egui::vec2(
                (content_w + pad_x * 2.0).min((screen.width() * 0.46).max(120.0)),
                h,
            ),
        );
        let card = from_layout(stage.place("pin", Layer::Info, to_layout(want), Shift::Down));
        paint_hud_panel(p, card, pal, pal.r1, Some(pal.process));
        let mut y = card.top() + pad_y;
        let hh = gh.size().y;
        p.galley(Pos2::new(card.left() + pad_x, y), gh, pal.process);
        y += hh + 2.0;
        p.line_segment(
            [
                Pos2::new(card.left() + pad_x, y),
                Pos2::new(card.right() - pad_x, y),
            ],
            Stroke::new(1.0, pal.border_subtle),
        );
        y += 3.0;
        for (g, color) in galleys {
            let lh = g.size().y;
            p.galley(Pos2::new(card.left() + pad_x, y), g, color);
            y += lh + 2.5;
        }
    }
}

#[cfg(test)]
mod tests;
