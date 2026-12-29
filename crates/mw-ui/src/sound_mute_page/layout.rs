//! 单独静音子页的布局几何：标题栏、搜索框、可滚动列表行与底部按钮。

use super::SoundMutePage;
use crate::draw::Rect;
use crate::theme::PAD;
use crate::widgets::TOGGLE_WIDTH;

const WIDTH: f32 = 620.0;
const HEIGHT: f32 = 460.0;
pub(super) const ROW_H: f32 = 30.0;
const FOOTER_H: f32 = 52.0;
/// 底部按钮：全部恢复、返回。
pub(super) const BUTTONS: usize = 2;

pub(super) struct Geometry {
    pub(super) panel: Rect,
    pub(super) search: Rect,
    pub(super) list: Rect,
    pub(super) visible: usize,
    pub(super) buttons: [Rect; BUTTONS],
}

impl SoundMutePage {
    /// 计算给定逻辑视口大小下的界面矩形。
    pub(super) fn geometry(size: (f32, f32)) -> Geometry {
        let w = WIDTH.min((size.0 - 12.0).max(220.0));
        let h = HEIGHT.min((size.1 - 12.0).max(180.0));
        let panel = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let inner = (w - 2.0 * PAD).max(120.0);
        let search_w = (230.0f32).min((inner * 0.56).max(110.0));
        let search = Rect::new(
            panel.right() - PAD - search_w,
            panel.y + 8.0,
            search_w,
            24.0,
        );
        let top = panel.y + 42.0;
        let visible = ((panel.bottom() - FOOTER_H - top) / ROW_H).floor().max(1.0) as usize;
        let list = Rect::new(panel.x + PAD, top, inner, visible as f32 * ROW_H);
        let btn_w = (128.0f32).min((inner - 10.0) * 0.5);
        let btn_y = panel.bottom() - 46.0;
        let buttons = [
            Rect::new(panel.x + PAD, btn_y, btn_w, 24.0),
            Rect::new(panel.right() - PAD - btn_w, btn_y, btn_w, 24.0),
        ];
        Geometry {
            panel,
            search,
            list,
            visible,
            buttons,
        }
    }

    /// 列表第 `line` 行的矩形：`(整行, 试听按钮, 静音开关热区, 开关本体)`。
    pub(super) fn row_rects(g: &Geometry, line: usize) -> (Rect, Rect, Rect, Rect) {
        let right_pad = 10.0;
        let row = Rect::new(
            g.list.x,
            g.list.y + line as f32 * ROW_H,
            (g.list.w - right_pad).max(100.0),
            ROW_H - 3.0,
        );
        let toggle_h = crate::widgets::TOGGLE_HEIGHT;
        let toggle = Rect::new(
            row.right() - TOGGLE_WIDTH - 6.0,
            row.y + (row.h - toggle_h) * 0.5,
            TOGGLE_WIDTH,
            toggle_h,
        );
        let mute_hit = Rect::new(
            toggle.x - 48.0,
            row.y + 2.0,
            48.0 + TOGGLE_WIDTH + 6.0,
            row.h - 4.0,
        );
        let preview = Rect::new(mute_hit.x - 58.0, row.y + 3.0, 52.0, row.h - 6.0);
        (row, preview, mute_hit, toggle)
    }
}
