//! 库网终端取液体到空桶：单机与联机共用选桶与数量守恒校验。

use crate::voxel_ui::VoxelUi;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_play::{fluid_bucket_item, VoxelGame, EMPTY_BUCKET, FLUID_BUCKET_ML, MAX_MOVE_QTY};
use mw_world::BlockPos;

/// 已计划好的整桶取液方案：空桶格、液体登记键、桶数、满桶后的背包状态。
pub(super) struct FluidTakePlan {
    pub(super) slot: usize,
    pub(super) fluid: String,
    pub(super) buckets: u32,
    pub(super) next: PlayerInv,
}

/// 优先选当前手持格里的空桶，其次选背包里第一格空桶（不收带附加数据的）。
fn find_empty_bucket(inv: &PlayerInv, items: &ItemRegistry) -> Option<(usize, u32)> {
    let bucket = items.id(EMPTY_BUCKET)?;
    let matches = |slot: usize| {
        inv.inv
            .get(slot)
            .filter(|s| s.item == bucket && s.data.is_none())
            .map(|s| s.count)
    };
    if let Some(count) = matches(inv.selected) {
        return Some((inv.selected, count));
    }
    (0..inv.inv.len()).find_map(|slot| matches(slot).map(|count| (slot, count)))
}

/// 找出放进背包后能整批装下且不超量的桶数与对应背包状态。
fn fit_filled_buckets(
    inv: &PlayerInv,
    items: &ItemRegistry,
    slot: usize,
    filled_id: ItemId,
    max_buckets: u32,
) -> Option<(u32, PlayerInv)> {
    let max_stack = items.max_stack(filled_id).max(1);
    for count in (1..=max_buckets).rev() {
        let mut next = inv.clone();
        if next
            .inv
            .take_from(slot, count)
            .is_none_or(|s| s.count < count)
        {
            continue;
        }
        let mut left = count;
        let mut overflow = false;
        while left > 0 {
            let take = left.min(max_stack);
            if next.give(items, ItemStack::new(filled_id, take)).is_some() {
                overflow = true;
                break;
            }
            left -= take;
        }
        if !overflow {
            return Some((count, next));
        }
    }
    None
}

/// 校验并规划一次整桶取液；失败时返回语言包词条键。
pub(super) fn plan_fluid_take(
    inv: &PlayerInv,
    items: &ItemRegistry,
    fluid_key: Option<&str>,
    amount_ml: u64,
) -> Result<FluidTakePlan, &'static str> {
    let want = (amount_ml / u64::from(FLUID_BUCKET_ML)).min(u64::from(MAX_MOVE_QTY)) as u32;
    if want == 0 {
        return Err("play.vault.fluid_too_little");
    }
    let Some(fluid) = fluid_key else {
        return Err("play.vault.fluid_unsupported");
    };
    let Some(filled_key) = fluid_bucket_item(fluid) else {
        return Err("play.vault.fluid_unsupported");
    };
    let Some(filled_id) = items.id(filled_key) else {
        return Err("play.vault.fluid_unsupported");
    };
    let Some((slot, empty_count)) = find_empty_bucket(inv, items) else {
        return Err("play.vault.fluid_no_bucket");
    };
    let max_buckets = want.min(empty_count);
    let Some((buckets, next)) = fit_filled_buckets(inv, items, slot, filled_id, max_buckets) else {
        return Err("play.vault.fluid_bag_full");
    };
    Ok(FluidTakePlan {
        slot,
        fluid: fluid.to_owned(),
        buckets,
        next,
    })
}

/// 从联机终端视图的流体行（`<id>:<fluid_key>`）提取流体着色映射。
pub(super) fn remote_fluid_keys(
    view: &mw_net::TerminalView,
) -> std::collections::HashMap<u32, String> {
    view.lines
        .iter()
        .filter(|l| l.fluid)
        .filter_map(|l| {
            let (id, key) = l.key.split_once(':')?;
            Some((id.parse::<u32>().ok()?, key.to_owned()))
        })
        .collect()
}

impl VoxelUi {
    /// 单机终端取出液体到手里的空桶，整批原子交换以保证数量守恒。
    pub(super) fn take_fluid_local(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        key: u32,
        amount_ml: u64,
    ) {
        let fluid_key = game.vault_fluid_key(key);
        let plan = self
            .ui
            .with_survival(|s| plan_fluid_take(s.inv, s.items, fluid_key.as_deref(), amount_ml));
        let plan = match plan {
            Ok(plan) => plan,
            Err(notice_key) => {
                self.online_terminal.set_notice(mw_ui::i18n::tr(notice_key));
                return;
            }
        };
        let ml = u64::from(plan.buckets) * u64::from(FLUID_BUCKET_ML);
        if game.vault_take_fluid_exact(pos, key, ml) == ml {
            self.ui.with_survival(|s| *s.inv = plan.next);
        }
    }

    /// 联机终端规划整桶取液命令；条件不满足时记下本地提示并返回 `None`。
    pub(super) fn plan_online_fluid_take(
        &mut self,
        fluid_key: Option<&str>,
        amount_ml: u64,
    ) -> Option<mw_net::VaultOp> {
        let plan = self
            .ui
            .with_survival(|s| plan_fluid_take(s.inv, s.items, fluid_key, amount_ml));
        match plan {
            Ok(plan) => Some(mw_net::VaultOp::TakeFluid {
                slot: plan.slot as u16,
                fluid: plan.fluid,
                buckets: plan.buckets,
            }),
            Err(notice_key) => {
                self.online_terminal.set_notice(mw_ui::i18n::tr(notice_key));
                None
            }
        }
    }
}

/// 从联机终端视图查找指定流体编号对应的稳定流体标识。
pub(super) fn remote_fluid_key(view: &mw_net::TerminalView, key: u32) -> Option<String> {
    let prefix = format!("{key}:");
    view.lines
        .iter()
        .find(|l| l.fluid && l.key.starts_with(&prefix))
        .and_then(|l| l.key.split_once(':').map(|(_, name)| name.to_owned()))
}
