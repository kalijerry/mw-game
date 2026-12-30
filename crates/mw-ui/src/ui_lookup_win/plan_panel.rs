//! 配方查询的只读算料面板。按目标数量展开，依据当前库存列出原料需求与净缺口。

use std::cell::RefCell;

use mw_items::bom::{IngredientPool, StockSource};
use mw_items::PlayerInv;

use crate::draw::Rect;
use crate::i18n::{locale, DEFAULT_LOCALE};
use crate::input::{is_left_press, Key, UiEvent};
use crate::layout_3col::Layout3Col;
use crate::recipe_planner::{
    build_plan_tree, summarize_ledger, PlanOptions, PlanTree, PlannerCatalog, PlannerRes,
    ResourceLedger,
};
use crate::recipe_window::{bounds_in, Page, Target};
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;

mod draw;

const MAX_COUNT: u64 = 9999;
const MAX_DEPTH: usize = 4;
const ROW_HEIGHT: f32 = 24.0;
const ROW_TOP: f32 = 102.0;

pub(crate) struct PlanPanel {
    target: Target,
    catalog: PlannerCatalog,
    options: PlanOptions,
    count: u64,
    tree: PlanTree,
    ledger: RefCell<(IngredientPool, ResourceLedger)>,
    page: usize,
}

impl PlanPanel {
    fn set_count(&mut self, count: u64) {
        let count = count.clamp(1, MAX_COUNT);
        if count != self.count {
            self.count = count;
            self.tree = build_plan_tree(
                &self.catalog,
                self.tree.nodes[0].res.clone(),
                count,
                &IngredientPool::new(),
                &self.options,
            );
            let (pool, ledger) = self.ledger.get_mut();
            *ledger = summarize_ledger(&self.tree, pool);
            self.page = 0;
        }
    }
}

fn local(zh: &'static str, en: &'static str) -> &'static str {
    if locale().as_str() == DEFAULT_LOCALE {
        zh
    } else {
        en
    }
}

fn panel_rect(size: (f32, f32)) -> Rect {
    let w = (size.0 - 16.0).min(484.0);
    let h = (size.1 - 16.0).min(392.0);
    Rect::new((size.0 - w) / 2.0, (size.1 - h) / 2.0, w, h)
}

struct Controls {
    less: Rect,
    more: Rect,
    back: Rect,
    prev: Rect,
    next: Rect,
    rows: usize,
}

impl Controls {
    fn new(panel: Rect) -> Self {
        let footer = panel.bottom() - 39.0;
        Self {
            less: Rect::new(panel.x + 12.0, panel.y + 39.0, 44.0, 32.0),
            more: Rect::new(panel.x + 100.0, panel.y + 39.0, 44.0, 32.0),
            back: Rect::new(panel.right() - 78.0, panel.y + 39.0, 66.0, 32.0),
            prev: Rect::new(panel.x + 12.0, footer, 44.0, 32.0),
            next: Rect::new(panel.right() - 56.0, footer, 44.0, 32.0),
            rows: (((footer - panel.y - ROW_TOP) / ROW_HEIGHT).floor() as usize).max(1),
        }
    }
}

impl Ui {
    fn plan_button(&self, lay: Layout3Col) -> Option<Rect> {
        if !matches!(
            self.dock.window.target(),
            Some(Target::Item { uses: false, .. })
        ) || self.dock.window.plus_menu.is_some()
            || self.rail.preset.is_some()
            || self.col_nav.action_menu.is_some()
        {
            return None;
        }
        let window = bounds_in(lay.recipe_area, &Page::default());
        // 与流程图按钮同排，保留其居中宽度和两键之间的间距。
        let width = (window.w - 130.0) / 2.0 - 8.0;
        let rect = Rect::new(window.right() - width, window.bottom() - 22.0, width, 22.0);
        let bottom = if self.col_nav.show_hint_bar {
            lay.recipe_area.bottom().min(self.size.1 - 26.0)
        } else {
            lay.recipe_area.bottom()
        };
        (width >= 55.0
            && rect.bottom() <= bottom
            && rect.intersect(lay.rail.primary_rect()).is_none()
            && lay.right_dock.is_none_or(|r| rect.intersect(r).is_none())
            && lay.dock_toggle.is_none_or(|r| rect.intersect(r).is_none()))
        .then_some(rect)
    }

    pub(super) fn open_plan_panel(&mut self, lay: Layout3Col, ev: &UiEvent, data: &Data) -> bool {
        let Some(button) = self.plan_button(lay) else {
            return false;
        };
        if !is_left_press(ev) || !button.contains(self.dock.pointer.0, self.dock.pointer.1) {
            return false;
        }
        let Some(target @ Target::Item { item, .. }) = self.dock.window.target().cloned() else {
            return false;
        };
        let catalog = PlannerCatalog::from_registries(data.items, data.recipes, &self.dock.book);
        let options = PlanOptions {
            recipe_overrides: self.bookmarks.preferred.clone(),
            reuse_held_stock: false,
            max_depth: MAX_DEPTH,
        };
        let res = PlannerRes::Item(data.items.get(item).key.clone());
        let pool = IngredientPool::new();
        let tree = build_plan_tree(&catalog, res, 1, &pool, &options);
        let ledger = summarize_ledger(&tree, &pool);
        self.plan_panel = Some(Box::new(PlanPanel {
            target,
            catalog,
            options,
            count: 1,
            tree,
            ledger: RefCell::new((pool, ledger)),
            page: 0,
        }));
        self.dock.focus = false;
        self.dock.push_sound(UiSound::Click);
        true
    }

    fn plan_panel_visible(&self) -> bool {
        self.plan_panel.as_ref().is_some_and(|plan| {
            self.dock.window.target() == Some(&plan.target) && self.layout_3col().is_some()
        })
    }

    pub(crate) fn plan_panel_event(&mut self, ev: &UiEvent) -> bool {
        if !self.plan_panel_visible() {
            self.plan_panel = None;
            return false;
        }
        if let UiEvent::Move { x, y } = *ev {
            self.dock.pointer = (x, y);
        }
        let controls = Controls::new(panel_rect(self.size));
        let (x, y) = self.dock.pointer;
        let clicked = |r: Rect| is_left_press(ev) && r.contains(x, y);
        let key = ev.key_info().map(|(key, _)| key);
        if key == Some(Key::ToggleRecipeOverlay) {
            self.plan_panel = None;
            return false;
        }
        if clicked(controls.back)
            || matches!(key, Some(Key::Escape | Key::Inventory | Key::LookupBack))
        {
            self.plan_panel = None;
            self.push_sound(UiSound::Back);
            return true;
        }
        let plan = self.plan_panel.as_mut().unwrap();
        let before = (plan.count, plan.page);
        let step = if ev.shift() { 10 } else { 1 };
        let scroll = ev.scroll_info().map_or(0, |(delta, _)| delta);
        if clicked(controls.less) || key == Some(Key::Left) {
            plan.set_count(plan.count.saturating_sub(step));
        } else if clicked(controls.more) || key == Some(Key::Right) {
            plan.set_count(plan.count.saturating_add(step));
        } else if clicked(controls.prev) || key == Some(Key::Up) || scroll < 0 {
            plan.page = plan.page.saturating_sub(1);
        } else if clicked(controls.next) || key == Some(Key::Down) || scroll > 0 {
            let (_, ledger) = plan.ledger.get_mut();
            let rows = ledger.raw_items.len() + ledger.fluids.len();
            plan.page = (plan.page + 1).min(rows.div_ceil(controls.rows).saturating_sub(1));
        }
        if (plan.count, plan.page) != before {
            self.push_sound(UiSound::Click);
        }
        true
    }

    fn plan_pool(&self, data: &Data, player: &PlayerInv) -> IngredientPool {
        if let Screen::Vault(vault) = &self.screen {
            return vault.ingredient_pool(data.items, player);
        }
        let stock = crate::card_stock::with_nearby(&self.screen, data, player, &self.nearby_stock);
        let mut pool = IngredientPool::new();
        for (id, count) in stock.total {
            let key = &data.items.get(id).key;
            let own = stock.own.get(&id).copied().unwrap_or_default();
            pool.add_item(StockSource::PlayerMain, key, u64::from(own));
            pool.add_item(
                StockSource::NearbyContainer,
                key,
                u64::from(count.saturating_sub(own)),
            );
        }
        pool
    }
}
