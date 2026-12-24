//! 从 `card` 拆出：`draw_card_controls`。

use super::*;

impl FlowView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_card_controls(
        &self,
        out: &mut DrawList,
        s: &Scene,
        at: usize,
        node: &Node,
        r: Rect,
        toggle: Rect,
        bn: Option<&mw_items::bom::BomNode>,
    ) {
        let tokens = out.look.tokens();
        let (c, z) = (s.camera, s.camera.zoom);
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        if let Some(rect) = self.switch_rect(node, r) {
            let now = node.way.map_or(0, |w| w + 1);
            let total = self.book.ways(node.res).len().to_string();
            let now_s = now.to_string();
            let label = if now == 0 {
                tr("ui.flow.craft")
            } else {
                tr_args("ui.flow.way", &[("n", &now_s), ("total", &total)])
            };
            let b = screen(c, rect);
            out.fill_rounded(b, rad, tokens.surface_console);
            out.frame_rounded(b, rad, tokens.border_subtle, 1.0);
            out.styled_text(
                b.x + b.w * 0.5,
                b.y + 2.0 * z,
                label,
                (FONT_MICRO - 1.0) * z,
                FontStyle::Semibold,
                Some((b.w - 4.0).max(8.0)),
                tokens.text_primary,
                Align::Center,
            );
        }
        if !node.inputs.is_empty() {
            let b = screen(c, toggle);
            out.fill_rounded(b, rad, tokens.surface_console);
            out.frame_rounded(b, rad, tokens.border_default, 1.0);
            let sym = if s.expanded[at] { "−" } else { "+" };
            out.styled_text(
                b.x + b.w * 0.5,
                b.y + (b.h - FONT_CAPTION * z) * 0.5,
                sym,
                FONT_CAPTION * z,
                FontStyle::Semibold,
                None,
                tokens.text_primary,
                Align::Center,
            );
        }
        if node.inputs.iter().any(|e| e.back) || bn.is_some_and(|n| n.cycle_broken) {
            let badge_r = Rect::new(
                c.x + (r.right() - 40.0) * z,
                c.y + (r.y + 39.0) * z,
                36.0 * z,
                14.0 * z,
            );
            metal_badge(
                out,
                badge_r,
                &tr("ui.flow.loop"),
                tokens.func_danger.fg,
                tokens.func_danger.bg,
                tokens.func_danger.border,
            );
        } else if bn.is_some_and(|n| n.unresolved) {
            let badge_r = Rect::new(
                c.x + (r.right() - 56.0) * z,
                c.y + (r.y + 39.0) * z,
                52.0 * z,
                14.0 * z,
            );
            metal_badge(
                out,
                badge_r,
                &tr("ui.flow.unresolved"),
                tokens.func_power.fg,
                tokens.func_power.bg,
                tokens.func_power.border,
            );
        }
    }
}
