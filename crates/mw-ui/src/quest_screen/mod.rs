//! 任务书窗口：左边章节栏，中间可拖动缩放的任务节点图，右边任务详情。
//!
//! 界面只认 `mw-quest` 的书和进度：宿主用 [`crate::Ui::set_quests`] 交快照，玩家的
//! 领取、交付、勾选以 [`UiAction::Quest`](crate::UiAction::Quest) 交回去。追踪哪几条、
//! 看到哪一章、缩放多少是界面自己的状态，不经宿主。

mod buttons;
mod detail;
mod draw;
mod editor;
mod events;
mod geom;
mod graph;
mod model;
mod search;
mod side;
mod text;
pub(crate) mod tracker;

use mw_items::ItemId;
use mw_quest::{Book, Layer, Progress, Snapshot};

use crate::draw::Rect;
use crate::ui_audio::UiSound;
use model::{Marks, Model};

/// 最多同时追踪几条。
pub const MAX_TRACKED: usize = 3;

/// 玩家正在看哪里。关窗后保留。
#[derive(Debug)]
struct View {
    chapter: usize,
    /// 画布中心对着的图上坐标（缩放 1 时的像素）。
    pan: (f32, f32),
    zoom: f32,
    selected: Option<usize>,
    /// 多选一奖励选了第几项。
    picks: Vec<usize>,
    chapter_scroll: f32,
    /// 章节栏里展开的分组；`None` 表示还没动过，只展开当前章节所在的组。
    open_groups: Option<Vec<String>>,
    detail_scroll: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            chapter: 0,
            pan: (0.0, 0.0),
            zoom: 1.0,
            selected: None,
            picks: Vec::new(),
            chapter_scroll: 0.0,
            open_groups: None,
            detail_scroll: 0.0,
        }
    }
}

/// 一次按住拖动。
#[derive(Clone, Copy, Debug)]
struct Drag {
    from: (f32, f32),
    pan: (f32, f32),
    moved: bool,
    /// 编辑时按在节点上，拖的是节点。
    node: Option<usize>,
}

/// 任务书的全部界面状态。
#[derive(Debug)]
pub struct QuestScreen {
    /// 手里这本书，编辑时先改它。
    layer: Layer,
    model: Model,
    marks: Marks,
    progress: Progress,
    player: u64,
    revision: u64,
    /// 追踪中的任务标识。
    tracked: Vec<String>,
    lang: String,
    view: View,
    size: (f32, f32),
    pointer: (f32, f32),
    drag: Option<Drag>,
    search: search::Search,
    /// 玩家刚点了要查配方的物品。
    pub(crate) lookup: Option<ItemId>,
    /// 配方页是从任务书点开的，关掉后回来。
    pub(crate) returning: bool,
    editable: bool,
    editor: editor::Editor,
    sounds: Vec<UiSound>,
}

impl QuestScreen {
    fn new(snapshot: &Snapshot, size: (f32, f32)) -> Option<Self> {
        let layer = snapshot.book.as_ref()?;
        let model = Model::new(&Book::build([layer]).0);
        let marks = Marks::new(&model, &snapshot.progress, snapshot.player);
        let mut screen = Self {
            layer: layer.clone(),
            model,
            marks,
            progress: snapshot.progress.clone(),
            player: snapshot.player,
            revision: snapshot.revision,
            tracked: Vec::new(),
            lang: "zh".into(),
            view: View::default(),
            size,
            pointer: (0.0, 0.0),
            drag: None,
            search: Default::default(),
            lookup: None,
            returning: false,
            editable: snapshot.can_edit,
            editor: Default::default(),
            sounds: Vec::new(),
        };
        screen.show_chapter(0);
        Some(screen)
    }

    /// 换上新快照，返回这次新完成的任务标题。
    fn update(&mut self, snapshot: &Snapshot) -> Vec<String> {
        if let Some(layer) = &snapshot.book {
            self.replace_book(layer.clone(), &Book::build([layer]).0);
            self.drag = None;
            self.editor.moving = None;
        }
        let same_player = self.player == snapshot.player;
        let done: Vec<String> = self
            .model
            .quests
            .iter()
            .filter(|q| {
                same_player && snapshot.progress.rounds(&q.id) > self.progress.rounds(&q.id)
            })
            .map(|q| q.title.get(&self.lang).to_owned())
            .collect();
        self.progress = snapshot.progress.clone();
        self.player = snapshot.player;
        self.revision = snapshot.revision;
        self.editable = snapshot.can_edit;
        if !self.editable {
            self.editor = Default::default();
        }
        self.refresh_marks();
        done
    }

    /// 换一本书，尽量留在原来的章节和任务上。
    fn replace_book(&mut self, layer: Layer, book: &Book) {
        let keep = self.view.selected.map(|i| self.model.quests[i].id.clone());
        let chapter = self
            .model
            .chapters
            .get(self.view.chapter)
            .map(|c| c.id.clone());
        self.layer = layer;
        self.model = Model::new(book);
        self.search.invalidate();
        self.view.selected = keep.and_then(|id| self.model.index(&id));
        self.view.chapter = chapter
            .and_then(|id| self.model.chapters.iter().position(|c| c.id == id))
            .unwrap_or(0);
        self.refresh_marks();
    }

    fn refresh_marks(&mut self) {
        self.marks = Marks::new(&self.model, &self.progress, self.player);
        if self.editor.on {
            // 编辑时隐藏任务也要看得见。
            self.marks
                .quests
                .iter_mut()
                .for_each(|m| m.concealed = false);
        }
    }

    /// 书的版本，宿主据此决定快照要不要带整本书。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 搜索框是否在收字。
    pub fn typing(&self) -> bool {
        self.search.focused || self.editor.field.is_some() || self.editor.picker.is_some()
    }

    /// 正在看的任务标识。
    pub fn selected(&self) -> Option<&str> {
        let i = self.view.selected?;
        Some(&self.model.quests[i].id)
    }

    /// 全书现在有几个任务可领奖励。
    pub(crate) fn claimable(&self) -> usize {
        self.marks.chapters.iter().map(|t| t.claimable).sum()
    }

    /// 追踪中的任务标识。
    pub fn tracked(&self) -> &[String] {
        &self.tracked
    }

    /// 当前缩放倍数。
    pub fn zoom(&self) -> f32 {
        self.view.zoom
    }

    /// 某个任务节点此刻在屏幕上的位置；不在当前章节或画布外时为 `None`。
    pub fn node_rect(&self, id: &str) -> Option<Rect> {
        let i = self.model.index(id)?;
        if self.model.chapter_of(i) != Some(self.view.chapter) || self.marks.quests[i].concealed {
            return None;
        }
        let layout = self.layout();
        let r = self.node(&layout, i);
        layout.canvas.intersect(r).map(|_| r)
    }

    /// 切到某一章，把图摆在画布中间偏左。
    fn show_chapter(&mut self, chapter: usize) {
        self.view.chapter = chapter;
        self.reveal(chapter);
        self.view.selected = None;
        self.view.picks.clear();
        self.drag = None;
        let canvas = self.layout().canvas;
        let zoom = self.view.zoom;
        let mut min = (f32::MAX, f32::MAX);
        let mut max = (f32::MIN, f32::MIN);
        for &i in self.model.views.get(chapter).map_or(&[][..], |v| &v.quests) {
            let (x, y) = geom::at(self.model.quests[i].pos);
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x), max.1.max(y));
        }
        if min.0 > max.0 {
            self.view.pan = (0.0, 0.0);
            return;
        }
        // 放得下就居中，放不下就从左上角看起。
        let centre = |lo: f32, hi: f32, room: f32| {
            let half = room / zoom / 2.0;
            ((lo + hi) / 2.0).min(lo + half - geom::STEP)
        };
        self.view.pan = (
            centre(min.0, max.0, canvas.w),
            centre(min.1, max.1, canvas.h),
        );
    }

    /// 选中一个任务并让它出现在画布中间。
    fn jump(&mut self, quest: usize) {
        if let Some(c) = self.model.chapter_of(quest) {
            if c != self.view.chapter {
                self.show_chapter(c);
            }
        }
        self.select(quest);
        self.view.pan = geom::at(self.model.quests[quest].pos);
    }

    fn select(&mut self, quest: usize) {
        if self.view.selected != Some(quest) {
            self.editor.field = None;
            self.editor.confirm = None;
            self.editor.linking = false;
            self.view.selected = Some(quest);
            self.view.picks.clear();
            self.view.detail_scroll = 0.0;
        }
    }
}

impl QuestScreen {
    /// 取出并清空待播放的音效。
    pub(crate) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }
}

mod host;
