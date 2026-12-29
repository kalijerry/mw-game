//! 全量玩家行为统计面板：按综合 / 方块 / 生物筛选、多列升/降序排序与滚动表格。

mod draw;

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;
use mw_quest::PlayerStats;

/// 统计面板分类标签。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatsTab {
    /// 综合（游玩时长、距离、跳跃、死亡、睡眠、交易）。
    #[default]
    General,
    /// 方块与物品（挖掘、放置、合成、使用）。
    Blocks,
    /// 生物（击杀、被击杀）。
    Mobs,
}

impl StatsTab {
    /// 返回全部类别。
    pub const fn all() -> [Self; 3] {
        [Self::General, Self::Blocks, Self::Mobs]
    }

    /// 翻译键。
    pub const fn title_key(self) -> &'static str {
        match self {
            Self::General => "ui.stats.tab.general",
            Self::Blocks => "ui.stats.tab.blocks",
            Self::Mobs => "ui.stats.tab.mobs",
        }
    }
}

/// 玩家统计面板状态。
#[derive(Clone, Debug, Default)]
pub struct StatsScreen {
    /// 当前统计快照。
    pub stats: PlayerStats,
    /// 当前筛选类别。
    pub tab: StatsTab,
    /// 当前排序列索引（0=名称，其余对应数值列）。
    pub sort_col: usize,
    /// 是否降序排列。
    pub sort_desc: bool,
    /// 列表滚动偏移（行）。
    pub scroll: usize,
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl StatsScreen {
    /// 从最新统计构建面板。
    pub fn new(stats: PlayerStats) -> Self {
        Self {
            stats,
            sort_desc: true,
            ..Self::default()
        }
    }

    /// 同步最新玩家统计快照。
    pub fn sync(&mut self, stats: PlayerStats) {
        self.stats = stats;
    }

    /// 取出并清空待播放音效。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(crate) fn panel(size: (f32, f32)) -> Rect {
        let w = (size.0 - 32.0).clamp(320.0, 760.0);
        let h = (size.1 - 32.0).clamp(240.0, 520.0);
        Rect::new(
            ((size.0 - w) * 0.5).floor().max(0.0),
            ((size.1 - h) * 0.5).floor().max(0.0),
            w,
            h,
        )
    }

    pub(crate) fn back_rect(panel: Rect) -> Rect {
        Rect::new(panel.right() - 88.0, panel.y + 10.0, 76.0, 24.0)
    }

    pub(crate) fn tab_rect(panel: Rect, idx: usize) -> Rect {
        let gap = 6.0;
        let tw = ((panel.w - 24.0 - gap * 2.0) / 3.0).floor().max(60.0);
        Rect::new(
            panel.x + 12.0 + idx as f32 * (tw + gap),
            panel.y + 40.0,
            tw,
            24.0,
        )
    }

    pub(crate) fn header_rect(panel: Rect) -> Rect {
        Rect::new(panel.x + 12.0, panel.y + 72.0, panel.w - 24.0, 24.0)
    }

    pub(crate) fn table_rect(panel: Rect) -> Rect {
        Rect::new(
            panel.x + 12.0,
            panel.y + 98.0,
            panel.w - 24.0,
            (panel.h - 112.0).max(80.0),
        )
    }

    pub(crate) fn visible_rows(panel: Rect) -> usize {
        (Self::table_rect(panel).h / 22.0).floor().max(1.0) as usize
    }

    pub(crate) fn row_count(&self) -> usize {
        match self.tab {
            StatsTab::General => 11,
            StatsTab::Blocks => self.stats.blocks.len(),
            StatsTab::Mobs => self.stats.mobs.len(),
        }
    }

    /// 处理输入事件；返回 `true` 表示返回暂停菜单主页。
    pub fn event(&mut self, size: (f32, f32), pointer: (f32, f32), ev: &UiEvent) -> bool {
        self.pointer = pointer;
        let panel = Self::panel(size);
        let max_scroll = self.row_count().saturating_sub(Self::visible_rows(panel));
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return true;
            }
            UiEvent::Key(Key::Up) => self.scroll = self.scroll.saturating_sub(1),
            UiEvent::Key(Key::Down) => self.scroll = (self.scroll + 1).min(max_scroll),
            UiEvent::Scroll(dy) => {
                if dy > 0 {
                    self.scroll = self.scroll.saturating_sub(2);
                } else if dy < 0 {
                    self.scroll = (self.scroll + 2).min(max_scroll);
                }
            }
            UiEvent::Key(Key::Left | Key::PrevPage) => self.switch_tab(-1),
            UiEvent::Key(Key::Right | Key::NextPage) => self.switch_tab(1),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                if Self::back_rect(panel).contains(pointer.0, pointer.1) {
                    self.sounds.push(UiSound::Back);
                    return true;
                }
                for (i, tab) in StatsTab::all().into_iter().enumerate() {
                    if Self::tab_rect(panel, i).contains(pointer.0, pointer.1) {
                        self.tab = tab;
                        self.sort_col = 0;
                        self.sort_desc = tab != StatsTab::General;
                        self.scroll = 0;
                        self.sounds.push(UiSound::Click);
                        return false;
                    }
                }
                let hdr = Self::header_rect(panel);
                if hdr.contains(pointer.0, pointer.1) {
                    let cols = draw::col_rects(self.tab, hdr);
                    for (ci, r) in cols.into_iter().enumerate() {
                        if r.contains(pointer.0, pointer.1) {
                            if self.sort_col == ci {
                                self.sort_desc = !self.sort_desc;
                            } else {
                                self.sort_col = ci;
                                self.sort_desc = ci > 0;
                            }
                            self.scroll = 0;
                            self.sounds.push(UiSound::Click);
                            return false;
                        }
                    }
                }
            }
            _ => {}
        }
        false
    }

    fn switch_tab(&mut self, dir: i32) {
        let tabs = StatsTab::all();
        let cur = tabs.iter().position(|t| *t == self.tab).unwrap_or(0) as i32;
        let next = (cur + dir).rem_euclid(tabs.len() as i32) as usize;
        self.tab = tabs[next];
        self.sort_col = 0;
        self.sort_desc = self.tab != StatsTab::General;
        self.scroll = 0;
        self.sounds.push(UiSound::Click);
    }
}
