//! 生产流程图与多目标 BOM 视图：支持树状图与扁平 BOM 清单切换、
//! 多源只读库存池 `IngredientPool`、原地配方切换及 `PreferredRecipe` 覆盖。

pub mod bom_list;
mod bom_rows;
pub mod bom_tip;
mod card;
mod chain;
mod draw;
mod events;
mod layout;
mod picker;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_visual;
mod wire;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use mw_items::bom::{solve_targets, BomOptions, BomSummary, BomTarget, IngredientPool};
use mw_items::flow::{FlowBook, Graph, Res};
use mw_items::{Inventory, ItemRegistry, PreferredRecipe};

use crate::ui_audio::UiSound;
use layout::Layout;

const AUTO_ALL: usize = 24;
const AUTO_DEPTH: u32 = 3;
const COUNTS: [u64; 6] = [1, 4, 16, 64, 256, 1024];
const HEADER: f32 = 46.0;

/// 工艺视图的展示模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    /// 交互式工艺树状图。
    #[default]
    Tree,
    /// 扁平化 BOM 原料总表与缺口清单。
    FlatBom,
}

/// 一张打开着的流程图 / BOM 视图。
pub struct FlowView {
    book: Rc<FlowBook>,
    target: usize,
    count: u64,
    choices: HashMap<usize, Option<usize>>,
    preferred: PreferredRecipe,
    preferred_dirty: bool,
    view_mode: ViewMode,
    reuse_held: bool,
    picker: Option<picker::RecipePicker>,
    bom_list: bom_list::BomListState,
    pool_override: Option<IngredientPool>,
    shift_held: bool,
    toggled: HashSet<usize>,
    all: bool,
    back: Vec<usize>,
    size: (f32, f32),
    camera: Option<Camera>,
    pointer: (f32, f32),
    drag: Option<(f32, f32)>,
    pending_chain: Option<mw_items::craft_plan::ChainModeKind>,
    sounds: Vec<UiSound>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Camera {
    zoom: f32,
    x: f32,
    y: f32,
}

struct Scene {
    graph: Graph,
    layout: Layout,
    camera: Camera,
    expanded: Vec<bool>,
}

impl FlowView {
    /// `target` 没有出现在任何配方里时返回 `None`。
    pub(crate) fn new(book: Rc<FlowBook>, target: &Res, size: (f32, f32)) -> Option<Self> {
        let target = book.id(target)?;
        Some(Self {
            book,
            target,
            count: 1,
            choices: HashMap::new(),
            preferred: PreferredRecipe::new(),
            preferred_dirty: false,
            view_mode: ViewMode::Tree,
            reuse_held: true,
            picker: None,
            bom_list: bom_list::BomListState::default(),
            pool_override: None,
            shift_held: false,
            toggled: HashSet::new(),
            all: false,
            back: Vec::new(),
            size,
            camera: None,
            pointer: (-1.0, -1.0),
            drag: None,
            pending_chain: None,
            sounds: Vec::new(),
        })
    }

    /// 注入持久化首选配方覆盖表。
    pub fn set_preferred(&mut self, preferred: PreferredRecipe) {
        self.preferred = preferred;
        self.preferred_dirty = false;
    }

    /// 读取当前首选配方覆盖表。
    pub fn preferred(&self) -> &PreferredRecipe {
        &self.preferred
    }

    /// 取出并重置首选配方是否因原地切换而发生变更。
    pub fn take_preferred_changed(&mut self) -> bool {
        std::mem::take(&mut self.preferred_dirty)
    }

    /// 注入外部完整多源库存池快照（背包 + 行囊 + 容器 + 库网）。
    pub fn set_pool(&mut self, pool: Option<IngredientPool>) {
        self.pool_override = pool;
    }

    /// 当前视图模式（树状图或扁平 BOM）。
    pub fn view_mode(&self) -> ViewMode {
        self.view_mode
    }

    /// 是否开启“复用已有中间品”。
    pub fn reuse_held(&self) -> bool {
        self.reuse_held
    }

    /// 取出并清空流程图产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 手柄/键盘无修饰键导航：切换树状/BOM 视图、调整数量、滚动与缩放。
    pub(super) fn pad_key(&mut self, key: crate::input::Key, inv: &Inventory) -> bool {
        use crate::input::Key;
        match key {
            Key::Tab => {
                self.view_mode = match self.view_mode {
                    ViewMode::Tree => ViewMode::FlatBom,
                    ViewMode::FlatBom => ViewMode::Tree,
                };
                self.sounds.push(UiSound::Tab);
            }
            Key::BookmarkToggle => {
                self.reuse_held = !self.reuse_held;
                self.sounds.push(UiSound::Toggle(self.reuse_held));
            }
            Key::PrevPage => {
                let i = COUNTS.iter().position(|&n| n == self.count).unwrap_or(0);
                self.count = COUNTS[i.saturating_sub(1)];
                self.sounds.push(UiSound::Tick);
            }
            Key::NextPage => {
                let i = COUNTS.iter().position(|&n| n == self.count).unwrap_or(0);
                self.count = COUNTS[(i + 1).min(COUNTS.len() - 1)];
                self.sounds.push(UiSound::Tick);
            }
            Key::Enter if self.view_mode == ViewMode::FlatBom => {
                let on = self.bom_list.toggle_filter();
                self.sounds.push(UiSound::Toggle(on));
            }
            Key::Up | Key::Down if self.view_mode == ViewMode::FlatBom => {
                let vp = bom_list::list_viewport(self.size);
                self.bom_list
                    .scroll_by(if key == Key::Up { -2 } else { 2 }, vp.h * 4.0, vp.h);
            }
            Key::Left | Key::Right | Key::Up | Key::Down => {
                let mut c = self.scene(inv).camera;
                let step = 48.0;
                match key {
                    Key::Left => c.x += step,
                    Key::Right => c.x -= step,
                    Key::Up => c.y += step,
                    Key::Down => c.y -= step,
                    _ => {}
                }
                self.camera = Some(c);
            }
            _ => return false,
        }
        true
    }

    fn effective_choices(&self) -> HashMap<usize, Option<usize>> {
        let mut out = HashMap::new();
        for (key, rid) in &self.preferred {
            if let Some(res) = self.book.id_by_key(key) {
                if let Some(i) = self
                    .book
                    .ways(res)
                    .iter()
                    .position(|w| w.recipe_id.as_deref() == Some(rid.as_str()))
                {
                    out.insert(res, Some(i));
                }
            }
        }
        out.extend(self.choices.iter().map(|(&k, &v)| (k, v)));
        out
    }

    /// 基于统一只读 [`IngredientPool`] 求解当前目标的完整 [`BomSummary`]。
    pub fn bom_summary(&self, reg: &ItemRegistry, pool: &IngredientPool) -> BomSummary {
        let targets = [BomTarget::new(self.book.res_key(self.target), self.count)];
        let opts = BomOptions {
            reuse_held_intermediates: self.reuse_held,
            max_depth: mw_items::bom::DEFAULT_MAX_DEPTH,
        };
        solve_targets(&self.book, reg, &targets, &self.preferred, pool, opts)
    }

    fn graph_with_stock(&self, stock: &dyn Fn(&Res) -> u64) -> Graph {
        let choices = self.effective_choices();
        let src: &dyn Fn(&Res) -> u64 = if self.reuse_held { stock } else { &|_| 0 };
        self.book.graph(self.target, self.count, &choices, src)
    }

    fn graph(&self, inv: &Inventory) -> Graph {
        if let Some(pool) = &self.pool_override {
            let stock = |r: &Res| {
                self.book
                    .id(r)
                    .map_or(0, |id| pool.total(self.book.res_key(id)))
            };
            self.graph_with_stock(&stock)
        } else {
            let stock = |r: &Res| match r {
                Res::Item(i) => u64::from(inv.count(*i)),
                Res::Fluid(_) => 0,
            };
            self.graph_with_stock(&stock)
        }
    }

    fn expanded(&self, graph: &Graph) -> Vec<bool> {
        let mut depth = vec![u32::MAX; graph.nodes.len()];
        depth[0] = 0;
        for &i in &graph.order {
            for e in &graph.nodes[i].inputs {
                depth[e.from] = depth[e.from].min(depth[i].saturating_add(1));
            }
        }
        let small = graph.nodes.len() <= AUTO_ALL;
        graph
            .nodes
            .iter()
            .zip(depth)
            .map(|(n, d)| self.all || (small || d < AUTO_DEPTH) != self.toggled.contains(&n.res))
            .collect()
    }

    fn scene(&self, inv: &Inventory) -> Scene {
        self.scene_from_graph(self.graph(inv))
    }

    fn scene_from_graph(&self, graph: Graph) -> Scene {
        let expanded = self.expanded(&graph);
        let layout = layout::layout(&graph, &expanded);
        let camera = self.camera.unwrap_or_else(|| self.fit(&layout, 0.6));
        Scene {
            graph,
            layout,
            camera,
            expanded,
        }
    }

    fn fit(&self, l: &Layout, least: f32) -> Camera {
        let (w, h) = (self.size.0 - 32.0, self.size.1 - HEADER - 40.0);
        let zoom = (w / l.width).min(h / l.height).clamp(least, 1.4);
        let x = ((self.size.0 - l.width * zoom) / 2.0).max(16.0);
        let y = HEADER + 8.0 + ((h - l.height * zoom) / 2.0).max(0.0);
        Camera { zoom, x, y }
    }

    fn retarget(&mut self, res: usize) {
        self.target = res;
        self.picker = None;
        self.toggled.clear();
        self.all = false;
        self.camera = None;
    }
}
