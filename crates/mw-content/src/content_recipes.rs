//! Station recipes as machine recipes.

use crate::content::{err, ContentError};
use mw_items::{Kind, RecipeRegistry};
use mw_machine::{Mode, Recipe};

const MILLI: u64 = 1000;

/// `Process` recipes of one station as machine recipes. Their `energy` is the
/// whole batch, so power is energy over time and must come out whole.
pub(crate) fn machine_recipes(
    reg: &RecipeRegistry,
    station: &str,
    tier: u8,
) -> Result<Vec<Recipe>, ContentError> {
    let mut out = Vec::new();
    for (index, r) in reg
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| r.station == station)
    {
        let Kind::Process {
            inputs,
            time_ms,
            energy,
        } = &r.kind
        else {
            continue;
        };
        if *time_ms == 0 || u64::from(*energy) * MILLI % u64::from(*time_ms) != 0 {
            return err(format!(
                "recipe {}: energy {energy} over {time_ms} ms is not whole power",
                r.id
            ));
        }
        out.push(Recipe {
            id: index as u32,
            min_tier: tier,
            inputs: inputs.iter().map(|s| (s.item.0, s.count)).collect(),
            outputs: std::iter::once(&r.output)
                .chain(reg.extras(&r.id))
                .map(|s| (s.item.0, s.count))
                .collect(),
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: u64::from(*time_ms),
                power: u64::from(*energy) * MILLI / u64::from(*time_ms),
            }],
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::{ItemId, ItemStack};

    #[test]
    fn extra_outputs_reach_the_machine() {
        let stack = |id, n| ItemStack::new(ItemId(id), n);
        let recipe = mw_items::Recipe {
            id: "sift".to_owned(),
            station: "sieve".to_owned(),
            kind: Kind::Process {
                inputs: vec![stack(1, 4)],
                time_ms: 1000,
                energy: 0,
            },
            output: stack(2, 1),
        };
        let mut reg = RecipeRegistry::default();
        reg.add_with_extras(recipe, vec![stack(3, 2), stack(4, 1)])
            .unwrap();
        let made = machine_recipes(&reg, "sieve", 0).unwrap();
        assert_eq!(made[0].outputs, [(2, 1), (3, 2), (4, 1)]);
    }
}
