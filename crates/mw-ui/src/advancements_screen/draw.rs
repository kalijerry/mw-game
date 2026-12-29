//! 进度里程碑树界面绘制：三级框型（任务/目标/挑战）、分支连线与选中节点详情卡。

use super::AdvancementsScreen;
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::tokens::{Radius, FONT_CAPTION, FONT_H2};
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};
use mw_quest::{AdvFrame, AdvNode, AdvTab};

pub(super) const COLOR_TASK_DONE: Color = Color::rgb(0x4c9a68);
const COLOR_GOAL_DONE: Color = Color::rgb(0x3ba6c4);
const COLOR_CHALLENGE_DONE: Color = Color::rgb(0xd8a23a);
const COLOR_LOCKED: Color = Color::rgb(0x525763);
const COLOR_OPEN: Color = Color::rgb(0x8892a6);

impl AdvancementsScreen {
    /// 绘制完整进度里程碑树面板。
    pub fn draw(&self, size: (f32, f32), out: &mut DrawList) {
        let tokens = out.look.tokens();
        let panel = Self::panel(size);
        let rad = Radius::R3.corners();
        out.skin("panel_menu", panel, |out| {
            out.fill_rounded(panel, rad, tokens.surface_base.with_alpha(244));
            out.frame_rounded(panel, rad, tokens.border_default, 1.5);
        });
        let (done_all, total_all) = AdvTab::all().into_iter().fold((0, 0), |(d, t), tab| {
            let (td, tt) = self.tree.tab_progress(tab, &self.progress);
            (d + td, t + tt)
        });
        let header = tr_args(
            "ui.adv.title_count",
            &[
                ("done", &done_all.to_string()),
                ("total", &total_all.to_string()),
            ],
        );
        out.styled_text(
            panel.x + 14.0,
            panel.y + 12.0,
            header,
            FONT_H2,
            FontStyle::Semibold,
            Some((panel.w - 116.0).max(120.0)),
            tokens.text_primary,
            Align::Left,
        );
        let back = Self::back_rect(panel);
        draw_button(
            out,
            back,
            &tr("ui.lab.back"),
            &ButtonOptions {
                variant: ButtonVariant::Ghost,
                state: ButtonState {
                    hover: back.contains(self.pointer.0, self.pointer.1),
                    ..ButtonState::default()
                },
                ..ButtonOptions::default()
            },
        );
        for (i, tab) in AdvTab::all().into_iter().enumerate() {
            let r = Self::tab_rect(panel, i);
            let active = tab == self.tab;
            let (d, t) = self.tree.tab_progress(tab, &self.progress);
            let label = format!("{} {d}/{t}", tr(tab.title_key()));
            draw_button(
                out,
                r,
                &label,
                &ButtonOptions {
                    variant: if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    state: ButtonState {
                        active,
                        hover: r.contains(self.pointer.0, self.pointer.1),
                        ..ButtonState::default()
                    },
                    ..ButtonOptions::default()
                },
            );
        }
        let canvas = Self::canvas_rect(panel);
        out.fill_rounded(
            canvas,
            Radius::R2.corners(),
            tokens.surface_hud.with_alpha(200),
        );
        out.frame_rounded(canvas, Radius::R2.corners(), tokens.border_subtle, 1.0);
        let nodes = self.tree.nodes_in_tab(self.tab);
        out.with_clip(canvas, |out| {
            self.draw_edges(out, canvas, &nodes);
            for node in &nodes {
                self.draw_node(out, canvas, node);
            }
        });
        self.draw_detail(out, panel, canvas);
    }

    fn draw_edges(&self, out: &mut DrawList, canvas: Rect, nodes: &[&AdvNode]) {
        for node in nodes {
            let Some(parent_id) = node.parent.as_deref() else {
                continue;
            };
            let Some(parent) = nodes.iter().find(|n| n.id == parent_id) else {
                continue;
            };
            let a = self.node_rect(canvas, parent.pos);
            let b = self.node_rect(canvas, node.pos);
            let ax = a.right();
            let ay = a.y + a.h * 0.5;
            let bx = b.x;
            let by = b.y + b.h * 0.5;
            let mid = (ax + bx) * 0.5;
            let color = if self.progress.is_unlocked(&parent.id) {
                COLOR_TASK_DONE
            } else {
                COLOR_LOCKED
            };
            out.polyline(
                vec![[ax, ay], [mid, ay], [mid, by], [bx, by]],
                color,
                2.0,
                false,
            );
        }
    }

    fn draw_node(&self, out: &mut DrawList, canvas: Rect, node: &AdvNode) {
        let tokens = out.look.tokens();
        let rect = self.node_rect(canvas, node.pos);
        let unlocked = self.progress.is_unlocked(&node.id);
        let open = self.progress.parent_met(node);
        let selected = self.selected.as_deref() == Some(node.id.as_str());
        let border = if unlocked {
            match node.frame {
                AdvFrame::Task => COLOR_TASK_DONE,
                AdvFrame::Goal => COLOR_GOAL_DONE,
                AdvFrame::Challenge => COLOR_CHALLENGE_DONE,
            }
        } else if open {
            COLOR_OPEN
        } else {
            COLOR_LOCKED
        };
        let fill = if unlocked {
            border.with_alpha(58)
        } else {
            tokens.surface_elevated.with_alpha(230)
        };
        let stroke_w = if selected { 2.5 } else { 1.5 };
        match node.frame {
            AdvFrame::Task => {
                out.fill_rounded(rect, Radius::R2.corners(), fill);
                out.frame_rounded(rect, Radius::R2.corners(), border, stroke_w);
            }
            AdvFrame::Goal => {
                // 目标：切角菱边双线框。
                let c = 8.0;
                let pts = vec![
                    [rect.x + c, rect.y],
                    [rect.right() - c, rect.y],
                    [rect.right(), rect.y + c],
                    [rect.right(), rect.bottom() - c],
                    [rect.right() - c, rect.bottom()],
                    [rect.x + c, rect.bottom()],
                    [rect.x, rect.bottom() - c],
                    [rect.x, rect.y + c],
                ];
                out.fill_rounded(rect.inset(2.0), Radius::R1.corners(), fill);
                out.polyline(pts, border, stroke_w, true);
                out.frame_rounded(
                    rect.inset(4.0),
                    Radius::R1.corners(),
                    border.with_alpha(150),
                    1.0,
                );
            }
            AdvFrame::Challenge => {
                // 挑战：雕花阶梯金边双框。
                out.fill_rounded(rect, Radius::R1.corners(), fill);
                out.frame_rounded(rect, Radius::R1.corners(), border, stroke_w + 0.5);
                out.frame_rounded(rect.inset(3.5), Radius::R0.corners(), border, 1.0);
            }
        }
        let short = node.title.get(&self.lang);
        let mark = match node.frame {
            AdvFrame::Task => "T",
            AdvFrame::Goal => "G",
            AdvFrame::Challenge => "C",
        };
        out.styled_text(
            rect.x + rect.w * 0.5,
            rect.y + 8.0,
            if unlocked {
                format!("[{mark}] *")
            } else {
                format!("[{mark}]")
            },
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(rect.w - 6.0),
            border,
            Align::Center,
        );
        out.styled_text(
            rect.x + rect.w * 0.5,
            rect.bottom() + 2.0,
            short.to_owned(),
            FONT_CAPTION,
            FontStyle::Regular,
            Some(110.0),
            if unlocked || open {
                tokens.text_primary
            } else {
                tokens.text_secondary
            },
            Align::Center,
        );
    }
}
