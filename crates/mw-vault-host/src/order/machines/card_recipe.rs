//! 把供料口工艺卡对应到机器实际选用的配方。

use super::fluids::{recipe_exact_inputs, recipe_fits_inputs, sum_amounts};
use mw_factory_host::FactoryState;
use mw_items::{ItemId, ItemRegistry};
use mw_vault::card::Card;
use mw_vault::media::Medium;
use mw_world::BlockPos;

pub(crate) fn factory_item(factory: &FactoryState, items: &ItemRegistry, key: u32) -> Option<u32> {
    if key as usize >= items.len() {
        return None;
    }
    factory
        .industry
        .items()
        .id(&items.get(ItemId(key)).key)
        .map(|id| id.0)
}

pub(crate) fn card_recipe(
    factory: &FactoryState,
    items: &ItemRegistry,
    pos: BlockPos,
    card: &Card,
) -> Option<u32> {
    let item_in = sum_amounts(
        card.inputs
            .iter()
            .filter(|a| a.medium == Medium::Item)
            .filter_map(|a| Some((factory_item(factory, items, a.key)?, a.qty))),
    );
    let fluid_in = sum_amounts(
        card.inputs
            .iter()
            .filter(|a| a.medium == Medium::Fluid)
            .map(|a| (a.key, a.qty)),
    );
    let primary = card.outputs.first()?;
    let primary_item = (primary.medium == Medium::Item)
        .then(|| factory_item(factory, items, primary.key))
        .flatten();
    let recipes = factory.industry.shop.recipes_at(pos);
    let mut fits = recipes.iter().filter(|r| {
        let out_ok = match primary.medium {
            Medium::Item => r.outputs.first().map(|&(i, _)| i) == primary_item,
            Medium::Fluid => r
                .fluids
                .outputs
                .first()
                .is_some_and(|&(f, _)| f == primary.key),
        };
        out_ok && recipe_fits_inputs(r, &item_in, &fluid_in)
    });
    let first = fits.next()?;
    let best = std::iter::once(first)
        .chain(fits)
        .find(|r| recipe_exact_inputs(r, &item_in, &fluid_in))
        .unwrap_or(first);
    Some(best.id)
}
