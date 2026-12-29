//! 场景开场与步内动作执行：放置/移除方块、投放物品燃料、下达/取消订单与世界事件结算。

use crate::error::SceneError;
use crate::rules::SceneRules;
use crate::scene::{ItemPlacement, ItemSlot, OrderSpec, SceneAction};
use crate::snapshot::DroppedItemSnapshot;
use mw_machine::{Dropped, Factory};
use mw_world::{BlockPos, World, WorldEvent, AIR};

pub(crate) fn settle_events(
    world: &World,
    events: &mut Vec<WorldEvent>,
    factory: &mut Factory,
    rules: &SceneRules,
    dropped: &mut Vec<DroppedItemSnapshot>,
) {
    if events.is_empty() {
        return;
    }
    for d in factory.on_events(world, events) {
        record_dropped(d, rules, dropped);
    }
    events.clear();
}

fn record_dropped(d: Dropped, rules: &SceneRules, out: &mut Vec<DroppedItemSnapshot>) {
    for (item, count) in d.items {
        out.push(DroppedItemSnapshot {
            pos: [d.pos.x, d.pos.y, d.pos.z],
            item: rules.item_key(item),
            count,
        });
    }
}

pub(crate) fn apply_action(
    action: &SceneAction,
    rules: &SceneRules,
    world: &mut World,
    factory: &mut Factory,
    dropped: &mut Vec<DroppedItemSnapshot>,
) -> Result<(), SceneError> {
    match action {
        SceneAction::PlaceBlock { pos, block } => {
            let id = rules.block_id(block)?;
            world.set_block(BlockPos::new(pos[0], pos[1], pos[2]), id);
            let mut events = world.drain_events();
            settle_events(world, &mut events, factory, rules, dropped);
        }
        SceneAction::RemoveBlock { pos } => {
            world.set_block(BlockPos::new(pos[0], pos[1], pos[2]), AIR);
            let mut events = world.drain_events();
            settle_events(world, &mut events, factory, rules, dropped);
        }
        SceneAction::InsertItem {
            pos,
            slot,
            item,
            count,
        } => {
            apply_insert(
                &ItemPlacement {
                    pos: *pos,
                    slot: *slot,
                    item: item.clone(),
                    count: *count,
                },
                rules,
                factory,
            )?;
        }
        SceneAction::SetOrder {
            pos,
            recipe,
            batches,
            mode,
        } => {
            apply_order(
                &OrderSpec {
                    pos: *pos,
                    recipe: recipe.clone(),
                    batches: *batches,
                    mode: *mode,
                },
                rules,
                world,
                factory,
            )?;
        }
        SceneAction::CancelOrder { pos } => {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            let id = factory
                .machines
                .machine_at(at)
                .ok_or_else(|| SceneError::InvalidStep(format!("坐标 {pos:?} 不是机器")))?;
            factory.plant.machine_mut(id).cancel_order();
        }
    }
    Ok(())
}

pub(crate) fn apply_insert(
    item: &ItemPlacement,
    rules: &SceneRules,
    factory: &mut Factory,
) -> Result<(), SceneError> {
    let at = BlockPos::new(item.pos[0], item.pos[1], item.pos[2]);
    let item_id = rules.item_id(&item.item)?;
    let taken = match item.slot {
        ItemSlot::Fuel => {
            factory
                .power
                .insert_fuel(factory.plant.grid_mut(), at, item_id, item.count)
        }
        ItemSlot::Input | ItemSlot::Output => {
            let id = factory
                .machines
                .machine_at(at)
                .ok_or_else(|| SceneError::InvalidStep(format!("坐标 {:?} 不是机器", item.pos)))?;
            let mut machine = factory.plant.machine_mut(id);
            match item.slot {
                ItemSlot::Input => machine.input.insert(item_id, item.count),
                ItemSlot::Output => machine.output.insert(item_id, item.count),
                ItemSlot::Fuel => unreachable!(),
            }
        }
    };
    if taken < item.count {
        return Err(SceneError::InvalidStep(format!(
            "坐标 {:?} 无法全部放入 {} × {}（实际放入 {taken}）",
            item.pos, item.item, item.count
        )));
    }
    Ok(())
}

pub(crate) fn apply_order(
    order: &OrderSpec,
    rules: &SceneRules,
    world: &World,
    factory: &mut Factory,
) -> Result<(), SceneError> {
    let at = BlockPos::new(order.pos[0], order.pos[1], order.pos[2]);
    let block = world
        .chunk(at.chunk())
        .map(|c| c.get(at.local()))
        .unwrap_or(AIR);
    let recipe = rules.resolve_recipe(block, &order.recipe)?;
    let id = factory
        .machines
        .machine_at(at)
        .ok_or_else(|| SceneError::InvalidStep(format!("坐标 {:?} 不是机器", order.pos)))?;
    factory
        .plant
        .machine_mut(id)
        .set_order(recipe, order.batches, order.mode)
        .map_err(|e| SceneError::InvalidStep(e.to_owned()))
}
