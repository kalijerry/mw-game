//! `Ui` 上打开生产流程图的入口。

use std::rc::Rc;

use mw_items::flow::{FlowBook, Res};

use crate::flow_view::FlowView;
use crate::recipe_window::Target;
use crate::ui::{Data, Screen, Ui};

impl Ui {
    /// 打开做出 `target` 的流程图，叠在当前界面上。`data` 的配方表应已按范围过滤。
    pub fn open_flow(&mut self, data: &Data, target: &Res) {
        let book = FlowBook::new(data.items, data.recipes, self.dock.book.fluids());
        let mut flow = FlowView::new(Rc::new(book), target, self.size).map(Box::new);
        if let (Some(f), Screen::Vault(v)) = (flow.as_mut(), &self.screen) {
            f.set_preferred(self.bookmarks.preferred.clone());
            f.set_vault_dispatch_ctx(
                v.pattern_output_keys(data.items),
                v.vault_stock_keys(data.items),
            );
        }
        self.flow = flow;
        self.dock.focus = false;
    }

    /// 流程图是否开着。
    pub fn flow_open(&self) -> bool {
        self.flow.is_some()
    }

    /// 配方窗口正在查的东西的流程图；查的是全部流体时什么也不做。
    pub(crate) fn open_flow_from_window(&mut self, data: &Data) {
        let res = match self.dock.window.target() {
            Some(Target::Item { item, .. }) => Res::Item(*item),
            Some(Target::Fluid { key, .. }) => Res::Fluid(key.clone()),
            _ => return,
        };
        self.open_flow(data, &res);
    }

    /// 当打开库网终端时，按当前活动 `ChainMode` 配方组实时同步终端侧栏的可派单摘要。
    pub(crate) fn sync_vault_dispatch(&mut self, data: &Data, player: &mw_items::PlayerInv) {
        let Screen::Vault(v) = &mut self.screen else {
            return;
        };
        let group = self
            .rail
            .active_group_id(&self.bookmarks)
            .and_then(|gid| self.bookmarks.group(gid))
            .filter(|g| !g.entries.is_empty())
            .or_else(|| {
                self.bookmarks
                    .groups
                    .iter()
                    .find(|g| g.mode == mw_items::GroupMode::ChainMode && !g.entries.is_empty())
            });
        let Some(group) = group else {
            v.set_dispatch_plan(None);
            return;
        };
        let pool = v.ingredient_pool(data.items, player);
        let patterns = v.pattern_output_keys(data.items);
        let live = v.vault_stock_keys(data.items);
        let book = FlowBook::new(data.items, data.recipes, self.dock.book.fluids());
        let bom = mw_items::bom::solve_group(
            &book,
            data.items,
            group,
            &self.bookmarks.preferred,
            &pool,
            mw_items::bom::BomOptions::default(),
        );
        v.set_dispatch_plan(Some(mw_items::bom::partition_bom(
            &bom,
            Some(&book),
            &patterns,
            &live,
        )));
    }

    /// 返回当前界面可纳入填料预览与连锁规划的额外虚拟容器快照（库网终端或附近可用箱子；机器窗口不混入）。
    pub(crate) fn extra_container_snaps(
        &self,
        items: &mw_items::ItemRegistry,
    ) -> Vec<mw_items::fill_plan::ContainerSnap> {
        match &self.screen {
            Screen::Vault(v) => vec![v.vault_container_snap(items)],
            Screen::Machine(_) => Vec::new(),
            _ => crate::card_stock::virtual_nearby(&self.nearby_stock),
        }
    }

    /// 将 `BomDispatchPlan` 转为宿主要执行的工单预演请求动作。
    pub(crate) fn dispatch_plan_action(
        plan: &mw_items::bom::BomDispatchPlan,
    ) -> crate::action::UiAction {
        let missing_patterns = plan
            .manual_or_missing
            .iter()
            .filter(|m| m.reason == mw_items::bom::ManualReason::MissingPattern)
            .map(|m| m.item_key.clone())
            .collect();
        crate::action::UiAction::VaultOrderDispatchPlan {
            targets: plan.target_pairs(),
            local_steps: plan.local_steps(),
            missing_patterns,
        }
    }

    /// 同步未过滤的完整库网现货与已登记蓝图集合，供 `+` 填料与 BOM 派单使用。
    pub fn set_vault_catalog(
        &mut self,
        stock: std::collections::BTreeMap<u32, u64>,
        craftables: std::collections::BTreeSet<u32>,
    ) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_catalog(stock, craftables);
        }
    }

    /// 打开或刷新库网终端内的 BOM 工单派发预演确认弹窗。
    pub fn set_vault_dispatch_preview(
        &mut self,
        preview: Option<crate::vault_screen::VaultDispatchPreview>,
    ) {
        if let Screen::Vault(s) = &mut self.screen {
            s.set_dispatch_preview(preview);
        }
    }

    pub(crate) fn trigger_flow_chain(
        &mut self,
        item_key: &str,
        count: u64,
        mode: mw_items::craft_plan::ChainModeKind,
        reuse_held: bool,
        data: &Data,
        player: &mw_items::PlayerInv,
    ) -> Vec<crate::action::UiAction> {
        let book = FlowBook::new(data.items, data.recipes, &[]);
        let extra = self.extra_container_snaps(data.items);
        let snap = mw_items::fill_plan::FillSnapshot::from_player(player, &extra);
        let tier = crate::bookmark_rail::craft_btn::screen_tier(&self.screen);
        let targets = [mw_items::bom::BomTarget::new(item_key, count.max(1))];
        let res = mw_items::craft_plan::plan_chain_targets(
            &book,
            data.items,
            data.recipes,
            &snap,
            &targets,
            &self.bookmarks.preferred,
            tier,
            mode,
            reuse_held,
            &mw_items::bom::BomRules::default(),
        );
        self.finish_chain_trigger(res)
    }

    pub(crate) fn finish_chain_trigger(
        &mut self,
        res: Result<mw_items::craft_plan::CraftPlan, mw_items::craft_plan::PreflightError>,
    ) -> Vec<crate::action::UiAction> {
        use crate::ui_audio::UiSound;
        match res {
            Ok(plan) if !plan.steps.is_empty() => {
                self.rail.push_sound(UiSound::Click);
                if matches!(self.screen, Screen::Vault(_)) {
                    let steps = plan
                        .steps
                        .into_iter()
                        .map(|s| (s.recipe_id, s.runs))
                        .collect();
                    vec![crate::action::UiAction::VaultChainCraft {
                        steps,
                        pull_player: true,
                    }]
                } else {
                    vec![crate::action::UiAction::ChainCraft(
                        plan.to_spec(Vec::new()),
                    )]
                }
            }
            Ok(plan) if !plan.blocked_machine_steps.is_empty() => {
                self.rail.push_sound(UiSound::Denied);
                self.rail
                    .set_notice(crate::i18n::tr("ui.chain.err.station"));
                vec![]
            }
            Ok(_) => {
                self.rail.push_sound(UiSound::Denied);
                self.rail.set_notice(crate::i18n::tr("ui.chain.err.empty"));
                vec![]
            }
            Err(err) => {
                self.rail.push_sound(UiSound::Denied);
                let msg = crate::bookmark_rail::craft_btn::format_preflight_error(&err);
                self.rail.set_notice(msg);
                vec![]
            }
        }
    }
}
