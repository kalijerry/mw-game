//! 单机库网终端的完整目录同步与 BOM 工单预演/幂等派发。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::bom::deduct_live_stock;
use mw_play::{VaultFilter, VoxelGame};
use mw_ui::{DispatchRow, DispatchTargetPreview, VaultDispatchPreview};
use mw_world::BlockPos;

use crate::voxel_ui::VoxelUi;

impl VoxelUi {
    /// 同步单机终端未过滤的完整现货与已登记蓝图集合，供 `+` 填料与 BOM 派单使用。
    pub(super) fn sync_local_vault_catalog(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        let all = VaultFilter {
            items: true,
            fluids: false,
            ..VaultFilter::default()
        };
        let Some(lines) = game.vault_lines(pos, &all) else {
            return;
        };
        let mut stock = BTreeMap::new();
        let mut craftables = BTreeSet::new();
        for l in lines {
            if !l.fluid {
                if l.count > 0 {
                    stock.insert(l.key, l.count);
                }
                if l.craftable {
                    craftables.insert(l.key);
                }
            }
        }
        self.ui.ui.set_vault_catalog(stock, craftables);
    }

    /// 单机预演 BOM 可派单目标（调用 `mw-vault::plan::expand` 与 `Plan::confirmable()`）。
    pub(super) fn plan_local_dispatch(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        targets: &[(String, u64)],
        local_steps: &[(String, u32)],
        missing_patterns: &[String],
    ) {
        let live = game.vault_item_stock(pos).unwrap_or_default();
        let net = deduct_live_stock(targets, &live);
        if net.is_empty() {
            self.online_terminal
                .set_notice(mw_ui::i18n::tr("ui.vault.dispatch.already_stocked"));
            return;
        }
        let mut previews = Vec::new();
        for (key, qty) in net {
            let Some(id) = game.items().id(&key) else {
                continue;
            };
            let Some(plan) = game.order_plan(pos, id.0, qty) else {
                continue;
            };
            let rows = plan
                .rows
                .into_iter()
                .map(|r| DispatchRow {
                    item: r.item,
                    used: r.used,
                    missing: r.missing,
                    made: r.made,
                })
                .collect();
            previews.push(DispatchTargetPreview {
                item_key: key,
                item: id.0,
                qty,
                ready: plan.ready,
                rows,
            });
        }
        self.ui
            .ui
            .set_vault_dispatch_preview(Some(VaultDispatchPreview {
                targets: previews,
                local_steps: local_steps.to_vec(),
                missing_patterns: missing_patterns.to_vec(),
            }));
    }

    /// 玩家确认后按最新现货二次扣减并批量启动单机库网工单。
    pub(super) fn confirm_local_dispatch(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        targets: &[(String, u64)],
    ) {
        let live = game.vault_item_stock(pos).unwrap_or_default();
        let net = deduct_live_stock(targets, &live);
        if net.is_empty() {
            self.online_terminal
                .set_notice(mw_ui::i18n::tr("ui.vault.dispatch.already_stocked"));
            return;
        }
        let mut started = 0usize;
        let mut failed = false;
        for (key, qty) in net {
            if let Some(id) = game.items().id(&key) {
                if game.order_start(pos, id.0, qty) {
                    started += 1;
                } else {
                    failed = true;
                }
            }
        }
        let msg = if failed {
            mw_ui::i18n::tr("ui.vault.dispatch.rejected")
        } else {
            mw_ui::i18n::tr_args(
                "ui.vault.dispatch.dispatched",
                &[("n", &started.to_string())],
            )
        };
        self.online_terminal.set_notice(msg);
    }
}
