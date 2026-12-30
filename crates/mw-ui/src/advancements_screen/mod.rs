//! 进度里程碑树界面：六大分支标签、父子连线树、三级框型与详情卡片。

mod detail;
mod draw;

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;
use mw_quest::{AdvProgress, AdvTab, AdvTree};

/// 进度里程碑树界面状态。
#[derive(Clone, Debug)]
pub struct AdvancementsScreen {
    /// 里程碑树定义。
    pub tree: AdvTree,
    /// 当前玩家的进度账本。
    pub progress: AdvProgress,
    /// 当前激活的顶层标签。
    pub tab: AdvTab,
    /// 当前选中的节点标识。
    pub selected: Option<String>,
    /// 水平滚动偏移（逻辑像素）。
    pub scroll_x: f32,
    /// 当前语言代码（`zh` / `en`）。
    pub lang: String,
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl Default for AdvancementsScreen {
    fn default() -> Self {
        Self::new(mw_quest::default_advancements(), AdvProgress::default())
    }
}

impl AdvancementsScreen {
    /// 用指定树与进度账本构建面板。
    pub fn new(tree: AdvTree, progress: AdvProgress) -> Self {
        let selected = tree
            .nodes_in_tab(AdvTab::Survival)
            .first()
            .map(|n| n.id.clone());
        Self {
            tree,
            progress,
            tab: AdvTab::Survival,
            selected,
            scroll_x: 0.0,
            lang: "zh".into(),
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 同步最新玩家进度与界面语言。
    pub fn sync(&mut self, progress: AdvProgress, lang: &str) {
        self.progress = progress;
        self.lang = lang.to_owned();
    }

    /// 取出并清空待播放音效。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(crate) fn panel(size: (f32, f32)) -> Rect {
        let w = (size.0 - 32.0).clamp(320.0, 860.0);
        let h = (size.1 - 32.0).clamp(240.0, 540.0);
        Rect::new(
            ((size.0 - w) * 0.5).floor().max(0.0),
            ((size.1 - h) * 0.5).floor().max(0.0),
            w,
            h,
        )
    }

    pub(crate) fn tab_rect(panel: Rect, idx: usize) -> Rect {
        let count = AdvTab::all().len() as f32;
        let gap = 4.0;
        let inner = (panel.w - 24.0 - gap * (count - 1.0)).max(120.0);
        let tw = (inner / count).floor();
        Rect::new(
            panel.x + 12.0 + idx as f32 * (tw + gap),
            panel.y + 40.0,
            tw,
            24.0,
        )
    }

    pub(crate) fn back_rect(panel: Rect) -> Rect {
        Rect::new(panel.right() - 88.0, panel.y + 10.0, 76.0, 24.0)
    }

    pub(crate) fn canvas_rect(panel: Rect) -> Rect {
        Rect::new(
            panel.x + 12.0,
            panel.y + 72.0,
            panel.w - 24.0,
            (panel.h - 170.0).max(80.0),
        )
    }

    pub(crate) fn node_rect(&self, canvas: Rect, pos: [i16; 2]) -> Rect {
        let cell_x = 122.0;
        let cell_y = 66.0;
        let x = canvas.x + 28.0 + pos[0] as f32 * cell_x - self.scroll_x;
        let y = canvas.y + 20.0 + pos[1] as f32 * cell_y;
        Rect::new(x, y, 52.0, 44.0)
    }

    /// 处理输入事件；返回 `true` 表示请求返回暂停菜单主页。
    pub fn event(&mut self, size: (f32, f32), pointer: (f32, f32), ev: &UiEvent) -> bool {
        self.pointer = pointer;
        let panel = Self::panel(size);
        let canvas = Self::canvas_rect(panel);
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return true;
            }
            UiEvent::Key(Key::Left | Key::PrevPage) => {
                self.switch_tab(-1);
            }
            UiEvent::Key(Key::Right | Key::NextPage) => {
                self.switch_tab(1);
            }
            UiEvent::Scroll(dy) => {
                self.scroll_x = (self.scroll_x - dy as f32 * 28.0).clamp(0.0, 640.0);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                if Self::back_rect(panel).contains(pointer.0, pointer.1) {
                    self.sounds.push(UiSound::Back);
                    return true;
                }
                for (i, tab) in AdvTab::all().into_iter().enumerate() {
                    if Self::tab_rect(panel, i).contains(pointer.0, pointer.1) {
                        self.tab = tab;
                        self.scroll_x = 0.0;
                        self.selected = self.tree.nodes_in_tab(tab).first().map(|n| n.id.clone());
                        self.sounds.push(UiSound::Click);
                        return false;
                    }
                }
                if canvas.contains(pointer.0, pointer.1) {
                    for node in self.tree.nodes_in_tab(self.tab) {
                        let r = self.node_rect(canvas, node.pos);
                        if r.contains(pointer.0, pointer.1) {
                            self.selected = Some(node.id.clone());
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
        let tabs = AdvTab::all();
        let cur = tabs.iter().position(|t| *t == self.tab).unwrap_or(0) as i32;
        let next = (cur + dir).rem_euclid(tabs.len() as i32) as usize;
        self.tab = tabs[next];
        self.scroll_x = 0.0;
        self.selected = self
            .tree
            .nodes_in_tab(self.tab)
            .first()
            .map(|n| n.id.clone());
        self.sounds.push(UiSound::Click);
    }
}
