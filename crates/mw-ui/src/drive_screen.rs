//! 磁盘驱动器窗口：左边是总容量读数与竖向容量条，右边是两列四行的磁盘槽。
//!
//! 界面不认识库网。外壳给出每个盘位里的盘（[`DriveDisk`]），点有盘的槽交出
//! [`UiAction::DriveEject`]，点空槽交出 [`UiAction::DriveInsert`]（插哪张由外壳按手持物品决定）；
//! 外壳处理后用 [`DriveScreen::set_disks`] 换上新状态。悬停盘显示已存储量。

mod marks;

use mw_items::{ItemId, ItemRegistry};

use crate::action::UiAction;
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::metal::{
    grouped, metal_bar, metal_panel, metal_vbar, plate, short_count, threshold_color, well,
};
use crate::theme::*;
use crate::tokens::FONT_MICRO;
use crate::ui_audio::UiSound;
use crate::widgets::tooltip_lines;
use marks::{disk_marks, signed};

/// 盘位里的一张盘。物品盘按件，流体盘按毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveDisk {
    /// 盘物品的编号，用来画图标。
    pub item: u32,
    pub name: String,
    pub used: u64,
    pub cap: u64,
    pub fluid: bool,
    /// 存入先进高的，取出先取低的。
    pub priority: i8,
    /// 指定了几种；没指定为 `None`。
    pub partition: Option<u32>,
}

const COLS: usize = 2;
const ROWS: usize = 4;
const PITCH: f32 = 44.0;
const CELL: f32 = 40.0;
const LEFT_W: f32 = 150.0;

pub struct DriveScreen {
    disks: Vec<Option<DriveDisk>>,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl DriveScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    /// `disks` 按盘位顺序，空位为 `None`；不足八个的补空。
    pub fn new(size: (f32, f32), disks: Vec<Option<DriveDisk>>) -> Self {
        let w = 3.0 * PAD + LEFT_W + COLS as f32 * PITCH - 4.0;
        let h = 58.0 + ROWS as f32 * PITCH - 4.0 + PAD + 4.0;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let mut s = Self {
            disks: vec![],
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        };
        s.set_disks(disks);
        s
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn set_disks(&mut self, mut disks: Vec<Option<DriveDisk>>) {
        disks.resize(COLS * ROWS, None);
        self.disks = disks;
    }

    pub fn disks(&self) -> &[Option<DriveDisk>] {
        &self.disks
    }

    /// 全部盘的已用与总容量。
    pub fn totals(&self) -> (u64, u64) {
        self.disks
            .iter()
            .flatten()
            .fold((0, 0), |(u, c), d| (u + d.used, c + d.cap))
    }

    /// 第 `i` 个盘位，行优先。
    pub fn slot_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.right() - PAD - COLS as f32 * PITCH + 4.0 + (i % COLS) as f32 * PITCH,
            self.rect.y + 58.0 + (i / COLS) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    fn bar_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 58.0,
            22.0,
            ROWS as f32 * PITCH - 4.0,
        )
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::Closed]
            }
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                vec![]
            }
            UiEvent::Press { button, .. } => {
                let (x, y) = self.pointer;
                let Some(slot) = (0..COLS * ROWS).find(|&i| self.slot_rect(i).contains(x, y))
                else {
                    return vec![];
                };
                let action = match (self.disks[slot].is_some(), button) {
                    (true, Button::Right) => UiAction::DrivePriority { slot },
                    (true, Button::Middle) => UiAction::DrivePartition { slot },
                    (true, _) => UiAction::DriveEject { slot },
                    (false, Button::Middle) => return vec![],
                    (false, _) => UiAction::DriveInsert { slot },
                };
                self.sounds.push(UiSound::Click);
                vec![action]
            }
            _ => vec![],
        }
    }

    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        metal_panel(out, self.rect, &crate::i18n::tr("ui.drive.title"));
        let (used, cap) = self.totals();
        let head = Rect::new(self.rect.x + PAD, self.rect.y + 30.0, LEFT_W, 22.0);
        plate(
            out,
            head,
            &format!("{} / {}", short_count(used), short_count(cap)),
        );
        let disks_head = Rect::new(
            self.slot_rect(0).x,
            self.rect.y + 30.0,
            COLS as f32 * PITCH - 4.0,
            22.0,
        );
        plate(out, disks_head, &crate::i18n::tr("ui.drive.disks"));
        let bar = self.bar_rect();
        let frac = if cap > 0 {
            (used as f32 / cap as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let all_fluid =
            self.disks.iter().flatten().count() > 0 && self.disks.iter().flatten().all(|d| d.fluid);
        let base_col = if all_fluid {
            tokens.func_fluid.fg
        } else {
            tokens.func_vault.fg
        };
        let color = threshold_color(tokens, frac, 0.85, 0.90, base_col);
        metal_vbar(out, bar, frac, color, true);
        let pct = if cap > 0 {
            format!("{}%", (frac * 100.0).round() as u32)
        } else {
            "0%".into()
        };
        out.styled_text(
            bar.right() + 8.0,
            bar.y + 4.0,
            pct,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(LEFT_W - bar.w - 12.0),
            color,
            Align::Left,
        );
        for i in 0..COLS * ROWS {
            let r = self.slot_rect(i);
            well(out, r, r.contains(self.pointer.0, self.pointer.1));
            match &self.disks[i] {
                Some(d) => {
                    let icon = r.inset(6.0);
                    if (d.item as usize) < items.len() {
                        out.item(
                            icon,
                            ItemId(d.item),
                            Color::rgb(items.get(ItemId(d.item)).color),
                        );
                    }
                    let df = if d.cap == 0 {
                        0.0
                    } else {
                        (d.used as f32 / d.cap as f32).clamp(0.0, 1.0)
                    };
                    let d_base = if d.fluid {
                        tokens.func_fluid.fg
                    } else {
                        tokens.func_vault.fg
                    };
                    let d_col = threshold_color(tokens, df, 0.85, 0.95, d_base);
                    metal_bar(
                        out,
                        Rect::new(r.x + 3.0, r.bottom() - 6.0, r.w - 6.0, 4.0),
                        df,
                        d_col,
                    );
                    disk_marks(out, r, d);
                }
                None => {
                    out.icon(
                        r.inset(12.0),
                        IconKind::Vault,
                        tokens.text_disabled.with_alpha(120),
                    );
                }
            }
        }
        self.draw_tip(out);
    }

    fn draw_tip(&self, out: &mut DrawList) {
        let (x, y) = self.pointer;
        let Some(i) = (0..COLS * ROWS).find(|&i| self.slot_rect(i).contains(x, y)) else {
            return;
        };
        match &self.disks[i] {
            Some(d) => {
                let unit = if d.fluid { " mL" } else { "" };
                let stored = crate::i18n::tr_args(
                    "ui.drive.tip.stored",
                    &[
                        ("used", &format!("{}{unit}", grouped(d.used))),
                        ("cap", &format!("{}{unit}", grouped(d.cap))),
                    ],
                );
                let setting = crate::i18n::tr_args(
                    "ui.drive.tip.priority",
                    &[("level", &signed(d.priority))],
                );
                let partition = match d.partition {
                    Some(n) => {
                        crate::i18n::tr_args("ui.drive.tip.only", &[("kinds", &n.to_string())])
                    }
                    None => crate::i18n::tr("ui.drive.tip.any"),
                };
                let hint = crate::i18n::tr("ui.drive.tip.eject");
                let more = crate::i18n::tr("ui.drive.tip.settings");
                let lines = [&d.name, &stored, &setting, &partition, &hint, &more];
                tooltip_lines(out, &lines.map(String::as_str), x, y, self.size);
            }
            None => {
                let t = crate::i18n::tr("ui.drive.empty");
                let hint = crate::i18n::tr("ui.drive.tip.insert");
                tooltip_lines(out, &[&t, &hint], x, y, self.size);
            }
        }
    }
}
