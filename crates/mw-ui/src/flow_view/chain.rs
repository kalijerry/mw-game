//! 将单条配方按 [`FlowBook`] 与 [`PreferredRecipe`] 展开为无环 `ChainMode` 配方组，
//! 并承载流程图顶栏按钮排版与库网工单一键派发状态。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::bom::{partition_bom, BomDispatchPlan, BomSummary, CycleGuard, IngredientPool};
use mw_items::flow::{FlowBook, Res};
use mw_items::{BookmarkEntry, GroupMode, PreferredRecipe, Recipe, RecipeGroup};

use super::ViewMode;
use crate::draw::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Back,
    DispatchOrder,
    ChainCraft,
    ViewMode,
    ReuseHeld,
    Fewer,
    More,
    All,
    Fit,
    Close,
}

/// 顶栏右侧的按钮；当库网终端打开且存在可派单蓝图目标时亮起「派发库网工单（N 项）」。
pub(super) fn buttons(
    size: (f32, f32),
    back: bool,
    mode: ViewMode,
    dispatch_count: usize,
) -> Vec<(Control, Rect)> {
    let mut right = size.0 - 8.0;
    let mut out = Vec::new();
    let tree = mode == ViewMode::Tree;
    let spec = [
        (Control::Close, 24.0, true),
        (Control::Fit, 58.0, tree),
        (Control::All, 68.0, tree),
        (Control::More, 24.0, true),
        (Control::Fewer, 24.0, true),
        (Control::ReuseHeld, 108.0, true),
        (Control::ViewMode, 78.0, true),
        (Control::ChainCraft, 74.0, true),
        (Control::DispatchOrder, 134.0, dispatch_count > 0),
        (Control::Back, 48.0, back),
    ];
    for (c, w, show) in spec {
        if show {
            right -= w;
            out.push((c, Rect::new(right, 11.0, w, 24.0)));
            right -= 5.0;
        }
    }
    out
}

/// 将单条配方按 [`FlowBook`] 与 [`PreferredRecipe`] 展开为无环 `ChainMode` 配方组。
pub fn expand_chain_group(
    book: &FlowBook,
    recipe: &Recipe,
    preferred: &PreferredRecipe,
) -> RecipeGroup {
    let out_res = Res::Item(recipe.output.item);
    let root_key = book.id(&out_res).map_or_else(
        || format!("item:{}", recipe.output.item.0),
        |id| book.res_key(id).to_owned(),
    );
    let mut group = RecipeGroup::new(
        format!("chain:{}", recipe.id),
        root_key.clone(),
        GroupMode::ChainMode,
    );
    let mut seen = BTreeSet::new();
    let mut guard = CycleGuard::new();
    let mut push = |rid: &str, out_key: &str| {
        if seen.insert(rid.to_owned()) {
            group.entries.push(BookmarkEntry::SavedRecipe {
                recipe_id: rid.to_owned(),
                output_key: out_key.to_owned(),
                target_count: 1,
                pinned_inputs: BTreeMap::new(),
            });
        }
    };
    push(&recipe.id, &root_key);
    if let Some(root_id) = book.id(&out_res) {
        let _ = guard.enter(root_key);
        let root_w = book
            .ways(root_id)
            .iter()
            .position(|w| w.recipe_id.as_deref() == Some(recipe.id.as_str()));
        if let Some(w) = root_w {
            for &(in_res, _) in &book.ways(root_id)[w].inputs {
                collect_chain(book, in_res, preferred, &mut guard, &mut push);
            }
        }
        guard.leave();
    }
    group.clamped()
}

fn collect_chain(
    book: &FlowBook,
    res_id: usize,
    preferred: &PreferredRecipe,
    guard: &mut CycleGuard,
    push: &mut impl FnMut(&str, &str),
) {
    let key = book.res_key(res_id);
    if guard.enter(key.to_owned()).is_err() {
        return;
    }
    let ways = book.ways(res_id);
    let chosen = preferred
        .get(key)
        .and_then(|rid| {
            ways.iter()
                .position(|w| w.recipe_id.as_deref() == Some(rid.as_str()))
        })
        .or_else(|| (ways.len() == 1).then_some(0))
        .or_else(|| book.default_way(res_id));
    if let Some(idx) = chosen {
        let way = &ways[idx];
        if !way
            .inputs
            .iter()
            .any(|&(r, _)| guard.contains(book.res_key(r)))
        {
            if let Some(rid) = way.recipe_id.as_deref() {
                push(rid, key);
            }
            for &(in_res, _) in &way.inputs {
                collect_chain(book, in_res, preferred, guard, push);
            }
        }
    }
    guard.leave();
}

impl super::FlowView {
    /// 当前视图模式（树状图或扁平 BOM）。
    pub fn view_mode(&self) -> ViewMode {
        self.view_mode
    }

    /// 是否开启“复用已有中间品”。
    pub fn reuse_held(&self) -> bool {
        self.reuse_held
    }

    /// 取出并清空流程图产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<crate::ui_audio::UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 注入库网已登记工艺蓝图集合与现货快照（由库网终端打开流程图时自动设置）。
    pub fn set_vault_dispatch_ctx(
        &mut self,
        patterns: BTreeSet<String>,
        stock: BTreeMap<String, u64>,
    ) {
        self.vault_patterns = Some(patterns);
        self.vault_stock = stock;
    }

    /// 结合当前 `BomSummary` 与库网蓝图集合计算可派单切分方案。
    pub fn dispatch_plan_for(&self, bom: &BomSummary) -> Option<BomDispatchPlan> {
        let patterns = self.vault_patterns.as_ref()?;
        Some(partition_bom(
            bom,
            Some(&self.book),
            patterns,
            &self.vault_stock,
        ))
    }

    /// 刷新顶栏可派单计数（在绘制前或事件前基于当前 `pool` 计算）。
    pub(crate) fn refresh_dispatch_count(
        &mut self,
        reg: &mw_items::ItemRegistry,
        pool: &IngredientPool,
    ) {
        let bom = self.bom_summary(reg, pool);
        self.dispatch_count = self
            .dispatch_plan_for(&bom)
            .map_or(0, |p| p.order_targets.len());
    }

    /// 取出流程图顶栏按钮或 `Shift+C` 触发的连锁合成请求 `(目标键, 数量, 模式, 复用中间品)`。
    pub(crate) fn take_chain_request(
        &mut self,
    ) -> Option<(String, u64, mw_items::craft_plan::ChainModeKind, bool)> {
        let mode = self.pending_chain.take()?;
        Some((
            self.book.res_key(self.target).to_owned(),
            self.count,
            mode,
            self.reuse_held,
        ))
    }

    /// 取出玩家点击「派发库网工单」后产出的派单切分请求。
    pub(crate) fn take_dispatch_request(
        &mut self,
        reg: &mw_items::ItemRegistry,
        pool: &IngredientPool,
    ) -> Option<BomDispatchPlan> {
        if !std::mem::take(&mut self.pending_dispatch) {
            return None;
        }
        let bom = self.bom_summary(reg, pool);
        self.dispatch_plan_for(&bom).filter(|p| p.has_orders())
    }
}
