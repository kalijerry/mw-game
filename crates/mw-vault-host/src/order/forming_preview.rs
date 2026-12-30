//! 从订单步骤提取已明确走向同一成型车间的配方。

use std::collections::BTreeMap;

use super::{machines, processor, JOB};
use mw_factory_host::FactoryState;
use mw_items::ItemRegistry;
use mw_vault::card::CardBook;
use mw_vault::job::Job;
use mw_vault::plan::Plan;
use mw_vault_site::Providers;

pub(super) fn forming_wait(
    plan: &Plan,
    book: &CardBook,
    providers: &Providers,
    factory: &FactoryState,
    items: &ItemRegistry,
) -> Option<(u32, u32)> {
    let mut workshops = BTreeMap::new();
    // 使用和开工一样的步骤顺序。一项对应一种配方，无需按批次展开。
    for step in Job::new(JOB, plan, processor()).pending {
        let card = book.get(step.card)?;
        let Some(port) = card.machine else { continue };
        let neighbors = machines::neighbors(Some(factory), providers.position(port)?);
        // 分单在开工时才确定目标机器，预览只覆盖唯一邻机的路线。
        let [(_, pos, machine)] = neighbors.as_slice() else {
            return None;
        };
        if factory.forming_preview(*pos, &[]).is_some() {
            let (_, recipes) = workshops
                .entry(*machine)
                .or_insert_with(|| (*pos, Vec::new()));
            recipes.push(machines::card_recipe(factory, items, *pos, card)?);
        }
    }
    // 只显示单个车间的等待，多个车间之间的等待可能重叠。
    let mut workshops = workshops.into_values();
    let (pos, recipes) = workshops.next()?;
    if workshops.next().is_some() {
        return None;
    }
    let (changes, wait_ms) = factory.forming_preview(pos, &recipes)?;
    (changes > 0).then_some((u32::try_from(changes).ok()?, u32::try_from(wait_ms).ok()?))
}
