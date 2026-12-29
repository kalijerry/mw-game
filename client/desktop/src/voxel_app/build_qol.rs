//! 建造效率套件的桌面端接线：虚影预览开关、快捷栏 9 预设热键与镜像/范围建构辅助。
//!
//! 不修改 `overlay/mod.rs` 与 `overlay/hud.rs`，所有标记经 `frame_marks` 注入双后端渲染。

use super::build_qol_draw::{ghost_cubes, mirror_cubes};
use super::Play;
use mw_play::{FrameOutput, MirrorAxis, Mode};
use mw_scene::scene::Cube;
use mw_ui::i18n::{tr, tr_args};
use std::time::Duration;
use winit::keyboard::KeyCode as Key;

impl Play {
    /// 生成本帧的朝向虚影预览与水平镜像对称线/镜像框标记。
    pub(super) fn build_qol_marks(&self, out: &FrameOutput) -> Vec<Cube> {
        let mut marks = Vec::new();
        if self.vui.ui.ui.settings.build_ghost_preview && !self.command.active() {
            let held = self
                .vui
                .ui
                .player()
                .inv
                .get(self.vui.ui.player().selected)
                .and_then(|s| self.game.bindings().block_of(s.item));
            if let Some(preview) = self.game.ghost_preview(out.target, &out.camera, held) {
                marks.extend(ghost_cubes(&preview));
            }
        }
        if let Some((axis, src, mirrored)) = self.game.mirror_preview_outline() {
            let y = (src.0[1] + src.1[1]).div_euclid(2);
            let (lo, hi) = match axis {
                MirrorAxis::X(_) => (
                    src.0[2].min(mirrored.0[2]) - 2,
                    src.1[2].max(mirrored.1[2]) + 2,
                ),
                MirrorAxis::Z(_) => (
                    src.0[0].min(mirrored.0[0]) - 2,
                    src.1[0].max(mirrored.1[0]) + 2,
                ),
            };
            marks.extend(mirror_cubes(axis, src, mirrored, y, lo, hi));
        }
        marks
    }

    /// `Ctrl+1..=9` 秒切创造快捷栏预设，`Ctrl+Shift+1..=9` 保存当前快捷栏预设。
    pub(super) fn handle_preset_hotkey(&mut self, raw: Key, down: bool, repeat: bool) -> bool {
        if !down || repeat || !self.locked || self.vui.ui.open() || !self.input.ctrl() {
            return false;
        }
        let Some(index) = digit_index(raw) else {
            return false;
        };
        if self.input.shift() {
            self.save_hotbar_preset(index);
        } else {
            self.load_hotbar_preset(index);
        }
        true
    }

    /// 保存当前创造快捷栏到指定预设槽（`0..9`）并原子落盘。
    pub(super) fn save_hotbar_preset(&mut self, index: usize) {
        let presets = &mut self.hotbar_presets;
        let saved = self.vui.ui.with_survival(|s| presets.save_slot(index, s));
        let msg = match saved {
            Ok(()) => match crate::storage::save_hotbar_presets(&self.hotbar_presets) {
                Ok(()) => tr_args(
                    "build_qol.preset.saved",
                    &[("slot", &(index + 1).to_string())],
                ),
                Err(err) => err,
            },
            Err(err) => err,
        };
        self.push_notice_for(msg, Duration::from_secs(2));
    }

    /// 从指定预设槽（`0..9`）秒切创造快捷栏；非创造模式拒绝且零副作用。
    pub(super) fn load_hotbar_preset(&mut self, index: usize) {
        if self.vui.ui.mode() != Mode::Creative {
            self.push_notice_for(tr("build_qol.preset.creative_only"), Duration::from_secs(2));
            return;
        }
        let game = &mut self.game;
        let presets = &self.hotbar_presets;
        let res = self
            .vui
            .ui
            .with_survival(|s| presets.load_slot(index, game, s));
        let msg = match res {
            Ok(_) => tr_args(
                "build_qol.preset.loaded",
                &[("slot", &(index + 1).to_string())],
            ),
            Err(err) => err,
        };
        self.push_notice_for(msg, Duration::from_secs(2));
    }

    /// 切换水平镜像对称线（仅创造/授权建筑师）；`None` 关闭。
    pub(super) fn set_mirror_assist(&mut self, axis: Option<MirrorAxis>) {
        let msg = match self.game.set_mirror_axis(axis) {
            Ok(()) => match axis {
                None => tr("build_qol.mirror.off"),
                Some(m) => tr_args(
                    "build_qol.mirror.set",
                    &[("axis", m.label()), ("coord", &m.coord().to_string())],
                ),
            },
            Err(key) => tr(key),
        };
        self.push_notice_for(msg, Duration::from_secs(2));
    }

    /// 若当前处于创造/授权态且已武装范围预览，则按 `//sculpt` 权威通道提交一次编辑并附单步撤回。
    pub(super) fn commit_range_preview(&mut self) {
        let cmd = match self.game.range_commit_command() {
            Ok(c) => c,
            Err(key) => {
                self.push_notice_for(tr(key), Duration::from_secs(2));
                return;
            }
        };
        if let Some(net) = &self.net {
            net.send_server_command(cmd);
        } else {
            self.push_notice_for(tr("build_qol.mirror.denied"), Duration::from_secs(2));
        }
    }

    /// 拦截客户端建造辅助快捷命令（`//ghost`、`//mirror`、`//range`、`//mset`、`//mreplace`）。
    pub(super) fn try_build_qol_chat(&mut self, submitted: &mw_chat::Submitted) -> bool {
        if !matches!(submitted, mw_chat::Submitted::Invalid(_)) {
            return false;
        }
        let Some(raw) = self
            .overlay
            .chat
            .line
            .last_submitted()
            .map(str::trim)
            .map(str::to_owned)
        else {
            return false;
        };
        let parts: Vec<&str> = raw.split_ascii_whitespace().collect();
        let Some((&cmd, rest)) = parts.split_first() else {
            return false;
        };
        match cmd.to_ascii_lowercase().as_str() {
            "//ghost" => {
                let next = match rest {
                    [] => !self.vui.ui.ui.settings.build_ghost_preview,
                    ["on"] => true,
                    ["off"] => false,
                    _ => return false,
                };
                self.vui.ui.ui.settings.build_ghost_preview = next;
                self.save_settings_now();
                let key = if next {
                    "build_qol.ghost.on"
                } else {
                    "build_qol.ghost.off"
                };
                self.push_notice_for(tr(key), Duration::from_secs(2));
                true
            }
            "//mirror" => {
                match rest {
                    ["off"] => self.set_mirror_assist(None),
                    [axis, coord] => match MirrorAxis::parse(axis, coord) {
                        Ok(m) => self.set_mirror_assist(Some(m)),
                        Err(e) => self.push_notice_for(e.to_string(), Duration::from_secs(2)),
                    },
                    [] => {
                        let next = if self.game.build_assist().mirror.is_some() {
                            None
                        } else {
                            let x = self.game.player().body.pos.x.floor() as mw_world::Coord;
                            Some(MirrorAxis::X(x))
                        };
                        self.set_mirror_assist(next);
                    }
                    _ => return false,
                }
                true
            }
            "//range" => {
                use mw_play::RangePreview;
                match rest {
                    ["off"] => {
                        let _ = self.game.set_range_preview(None);
                    }
                    ["apply"] => self.commit_range_preview(),
                    ["fill", pat] => match self.game.set_range_preview(Some(RangePreview::Fill {
                        pattern: (*pat).to_owned(),
                    })) {
                        Ok(()) => self.push_notice_for(
                            tr_args("build_qol.range.mode", &[("mode", &format!("fill {pat}"))]),
                            Duration::from_secs(2),
                        ),
                        Err(k) => self.push_notice_for(tr(k), Duration::from_secs(2)),
                    },
                    ["replace", to] => {
                        match self.game.set_range_preview(Some(RangePreview::Replace {
                            from: None,
                            to: (*to).to_owned(),
                        })) {
                            Ok(()) => self.push_notice_for(
                                tr_args(
                                    "build_qol.range.mode",
                                    &[("mode", &format!("replace {to}"))],
                                ),
                                Duration::from_secs(2),
                            ),
                            Err(k) => self.push_notice_for(tr(k), Duration::from_secs(2)),
                        }
                    }
                    ["replace", from, to] => {
                        match self.game.set_range_preview(Some(RangePreview::Replace {
                            from: Some((*from).to_owned()),
                            to: (*to).to_owned(),
                        })) {
                            Ok(()) => self.push_notice_for(
                                tr_args(
                                    "build_qol.range.mode",
                                    &[("mode", &format!("replace {from} {to}"))],
                                ),
                                Duration::from_secs(2),
                            ),
                            Err(k) => self.push_notice_for(tr(k), Duration::from_secs(2)),
                        }
                    }
                    _ => return false,
                }
                true
            }
            "//mset" | "//mreplace" => {
                if let Some(net) = &self.net {
                    net.send_server_command(raw);
                    true
                } else {
                    self.push_notice_for(tr("build_qol.mirror.denied"), Duration::from_secs(2));
                    true
                }
            }
            _ => false,
        }
    }
}

fn digit_index(raw: Key) -> Option<usize> {
    const DIGITS: [Key; 9] = [
        Key::Digit1,
        Key::Digit2,
        Key::Digit3,
        Key::Digit4,
        Key::Digit5,
        Key::Digit6,
        Key::Digit7,
        Key::Digit8,
        Key::Digit9,
    ];
    DIGITS.iter().position(|&k| k == raw)
}
