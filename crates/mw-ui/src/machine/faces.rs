//! 「玻璃」机器窗口内，按物品通行状态分组展示六个面。

use super::{FaceIo, MachineModel, MachineScreen};
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::i18n::{tr, tr_args};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_MICRO};
use crate::widgets::grid_width;

const FACE_KEYS: [&str; 6] = [
    "play.face.east",
    "play.face.west",
    "play.face.up",
    "play.face.down",
    "play.face.south",
    "play.face.north",
];
const HEIGHT: f32 = 12.0;
const GAP: f32 = 3.0;
const MARK_WIDTH: f32 = 23.0;

impl MachineScreen {
    /// 用机器内容下方的留白画面状态，格位不足时保留原有内容。
    pub(super) fn draw_face_groups(
        &self,
        machine: &dyn MachineModel,
        machine_bottom: f32,
        out: &mut DrawList,
    ) -> Option<String> {
        if out.look != Look::Glass {
            return None;
        }
        let faces = machine.face_io()?;
        let strip = Rect::new(self.origin.0, machine_bottom + 1.0, grid_width(9), HEIGHT);
        let viewport = Rect::new(2.0, 0.0, self.size.0 - 4.0, self.size.1);
        let strip = strip
            .intersect(self.rect)?
            .intersect(viewport)
            .filter(|strip| {
                strip.h >= HEIGHT
                    && !self
                        .panel
                        .slots
                        .iter()
                        .any(|(rect, _)| rect.intersect(*strip).is_some())
            })?;

        let tokens = out.look.tokens();
        let groups: [(FaceIo, &str, &[IconKind], Color); 4] = [
            (
                FaceIo::In,
                "play.face.in",
                &[IconKind::ArrowDown],
                tokens.func_logistics.fg,
            ),
            (
                FaceIo::Out,
                "play.face.out",
                &[IconKind::ArrowUp],
                tokens.func_power.fg,
            ),
            (
                FaceIo::Both,
                "play.face.both",
                &[IconKind::ArrowDown, IconKind::ArrowUp],
                tokens.accent_primary.fg,
            ),
            (
                FaceIo::Closed,
                "play.face.closed",
                &[IconKind::Lock],
                tokens.text_secondary,
            ),
        ];
        let group_count = groups
            .iter()
            .filter(|(mode, ..)| faces.contains(mode))
            .count() as f32;
        let cell_width = (strip.w - MARK_WIDTH * group_count - GAP * (group_count - 1.0))
            / FACE_KEYS.len() as f32;
        if cell_width < 18.0 {
            return None;
        }

        let (px, py) = self.panel.pointer;
        let mut left = strip.x;
        let mut hint = None;
        let corners = Radius::R1.corners();
        for (mode, key, icons, color) in groups {
            let sides = faces
                .into_iter()
                .zip(FACE_KEYS)
                .filter(|&(face, _)| face == mode);
            let count = sides.clone().count();
            if count == 0 {
                continue;
            }
            let card = Rect::new(
                left,
                strip.y,
                MARK_WIDTH + count as f32 * cell_width,
                HEIGHT,
            );
            out.fill_rounded(card, corners, color.with_alpha(26));
            out.frame_rounded(card, corners, color.with_alpha(100), 1.0);
            let marker = Rect::new(card.x, card.y, MARK_WIDTH, card.h);
            let icon_width = 9.0;
            let start = marker.x + (marker.w - icons.len() as f32 * icon_width) * 0.5;
            for (i, &icon) in icons.iter().enumerate() {
                let x = start + i as f32 * icon_width;
                out.icon(
                    Rect::new(x, strip.y + 1.5, icon_width, icon_width),
                    icon,
                    color,
                );
            }
            if marker.contains(px, py) {
                hint = Some(tr(key));
            }
            for (i, (_, side_key)) in sides.enumerate() {
                let x = marker.right() + i as f32 * cell_width;
                let side = Rect::new(x, strip.y, cell_width, HEIGHT);
                let name = tr(side_key);
                if side.contains(px, py) {
                    let mode = tr(key);
                    hint = Some(tr_args(
                        "play.face.line",
                        &[("side", &name), ("mode", &mode)],
                    ));
                }
                out.styled_text(
                    side.x + side.w * 0.5,
                    side.y,
                    name,
                    FONT_MICRO,
                    FontStyle::Regular,
                    Some(side.w - 4.0),
                    tokens.text_primary,
                    Align::Center,
                );
            }
            left = card.right() + GAP;
        }
        hint
    }
}
