//! 配方组导入导出弹窗绘制与几何布局。

use mw_items::bookmark_preset::PresetError;
use mw_items::GroupMode;

use super::draw::truncate;
use super::preset_dialog::{DialogMode, PresetDialog};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::{CYAN, GOOD, PANEL_EDGE, PANEL_LIGHT, SCRIM, TEXT, TEXT_DIM, TEXT_SIZE, WARN};
use crate::widgets::{button_state, draw_focus_ring, panel, ButtonState};

const PAD: f32 = 12.0;

pub(super) fn modal_layout(
    screen: (f32, f32),
    btn_count: usize,
    touch: bool,
) -> (Rect, Rect, Vec<Rect>) {
    let w = 420.0_f32.min((screen.0 - 24.0).max(240.0)).floor();
    let h = 300.0_f32.min((screen.1 - 24.0).max(200.0)).floor();
    let body = Rect::new(
        ((screen.0 - w) * 0.5).floor(),
        ((screen.1 - h) * 0.5).floor(),
        w,
        h,
    );
    let bh = if touch { 44.0 } else { 36.0 };
    let btn_y = body.bottom() - PAD - bh;
    let inner_w = (body.w - PAD * 2.0).max(60.0);
    let bw = ((inner_w - 8.0 * btn_count.saturating_sub(1) as f32) / btn_count.max(1) as f32)
        .floor()
        .max(36.0);
    let buttons = (0..btn_count)
        .map(|i| Rect::new(body.x + PAD + i as f32 * (bw + 8.0), btn_y, bw, bh))
        .collect();
    let preview = Rect::new(
        body.x + PAD,
        body.y + 52.0,
        inner_w,
        (btn_y - body.y - 62.0).max(56.0),
    );
    (body, preview, buttons)
}

fn error_text(err: &PresetError) -> String {
    match err {
        PresetError::PayloadTooLarge { max, .. } => {
            crate::i18n::tr_args("ui.preset.err.too_large", &[("max", &max.to_string())])
        }
        PresetError::InvalidJson(_) => crate::i18n::tr("ui.preset.err.invalid_json"),
        PresetError::UnsupportedVersion { found, expected } => crate::i18n::tr_args(
            "ui.preset.err.version",
            &[
                ("found", &found.to_string()),
                ("expected", &expected.to_string()),
            ],
        ),
        PresetError::TooManyEntries { max, .. } => {
            crate::i18n::tr_args("ui.preset.err.too_many", &[("max", &max.to_string())])
        }
    }
}

fn preview_summary(name: &str, count: usize, mode: GroupMode) -> String {
    let m = crate::i18n::tr(if mode == GroupMode::ChainMode {
        "ui.bookmark.mode.chain"
    } else {
        "ui.bookmark.mode.list"
    });
    crate::i18n::tr_args(
        "ui.preset.preview_group",
        &[("name", name), ("count", &count.to_string()), ("mode", &m)],
    )
}

impl PresetDialog {
    /// 绘制导入/导出模态弹窗与预览/告警区域。
    pub fn draw(&self, screen: (f32, f32), touch: bool, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, screen.0, screen.1), SCRIM);
        let (body, pbox, buttons) = modal_layout(screen, self.btn_count(), touch);
        let tk = if matches!(self.mode, DialogMode::Export { .. }) {
            "ui.preset.export_title"
        } else {
            "ui.preset.import_title"
        };
        panel(out, body, &crate::i18n::tr(tk));
        out.fill(pbox, PANEL_LIGHT);
        out.frame(pbox, PANEL_EDGE, 1.0);
        let (bx, mw) = (pbox.x + 8.0, pbox.w - 16.0);
        match &self.mode {
            DialogMode::Export {
                name,
                count,
                mode,
                json,
                ..
            } => {
                out.text(
                    body.x + PAD,
                    body.y + 30.0,
                    truncate(&preview_summary(name, *count, *mode), mw),
                    TEXT_SIZE - 1.0,
                    CYAN,
                    Align::Left,
                );
                for (i, line) in json.lines().take(7).enumerate() {
                    out.text(
                        bx,
                        pbox.y + 6.0 + i as f32 * 16.0,
                        truncate(line, mw),
                        TEXT_SIZE - 2.0,
                        TEXT_DIM,
                        Align::Left,
                    );
                }
            }
            DialogMode::Import { preview, .. } => {
                let mut y = pbox.y + 8.0;
                match preview {
                    None => out.text(
                        bx,
                        y,
                        truncate(&crate::i18n::tr("ui.preset.hint_paste"), mw),
                        TEXT_SIZE - 1.0,
                        TEXT_DIM,
                        Align::Left,
                    ),
                    Some(Err(err)) => {
                        out.frame(pbox, WARN, 1.5);
                        out.text(
                            bx,
                            y,
                            truncate(&error_text(err), mw),
                            TEXT_SIZE - 1.0,
                            WARN,
                            Align::Left,
                        );
                    }
                    Some(Ok(rep)) => {
                        out.text(
                            bx,
                            y,
                            truncate(
                                &preview_summary(
                                    &rep.group.name,
                                    rep.group.entries.len(),
                                    rep.group.mode,
                                ),
                                mw,
                            ),
                            TEXT_SIZE - 1.0,
                            GOOD,
                            Align::Left,
                        );
                        y += 22.0;
                        if !rep.unknown_items.is_empty() || !rep.unknown_recipes.is_empty() {
                            out.frame(pbox, WARN, 1.5);
                            out.text(
                                bx,
                                y,
                                truncate(&crate::i18n::tr("ui.preset.unknown_warn"), mw),
                                TEXT_SIZE - 1.0,
                                WARN,
                                Align::Left,
                            );
                            y += 18.0;
                            for (k, list) in [
                                ("ui.preset.unknown_items", &rep.unknown_items),
                                ("ui.preset.unknown_recipes", &rep.unknown_recipes),
                            ] {
                                if !list.is_empty() {
                                    let t = crate::i18n::tr_args(k, &[("keys", &list.join(", "))]);
                                    out.text(
                                        bx,
                                        y,
                                        truncate(&t, mw),
                                        TEXT_SIZE - 2.0,
                                        TEXT,
                                        Align::Left,
                                    );
                                    y += 16.0;
                                }
                            }
                        }
                    }
                }
            }
        }
        let specs: Vec<(String, bool, bool)> = match &self.mode {
            DialogMode::Export { copied, .. } => vec![
                (
                    crate::i18n::tr(if *copied {
                        "ui.preset.copied"
                    } else {
                        "ui.preset.copy"
                    }),
                    true,
                    *copied,
                ),
                (crate::i18n::tr("ui.preset.cancel"), true, false),
            ],
            DialogMode::Import { preview, .. } => vec![
                (crate::i18n::tr("ui.preset.paste"), true, false),
                (
                    crate::i18n::tr("ui.preset.confirm"),
                    matches!(preview, Some(Ok(_))),
                    matches!(preview, Some(Ok(_))),
                ),
                (crate::i18n::tr("ui.preset.cancel"), true, false),
            ],
        };
        for (i, ((label, enabled, active), &r)) in specs.into_iter().zip(&buttons).enumerate() {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            button_state(
                out,
                r,
                &label,
                ButtonState {
                    hover,
                    active,
                    enabled,
                    ..ButtonState::default()
                },
            );
            if i == self.focus_btn {
                draw_focus_ring(out, r);
            }
        }
    }
}
