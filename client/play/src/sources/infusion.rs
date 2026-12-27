//! 魔法站点做出来、配方表里没有的东西：注谐台（主材、副材加一级台）、熬釜（基料加釜）和缝纫台（布和补强板）。

use super::Book;
use mw_items::source::Way;
use mw_mod_magic::INFUSION_RECIPES;

const TABLE: &str = "infusion_table_t1";
const CAULDRON: &str = "brew_cauldron";
const SEWING: &str = "sewing_table";
/// 缝纫台做得出的工装和它们另要的补强板。
const GARMENTS: &[(&str, Option<&str>)] = &[
    ("work_jacket_t1", None),
    ("work_jacket_t2", Some("plate_bronze")),
    ("work_jacket_t3", Some("plate_steel")),
    ("work_hood_t1", None),
    ("work_gloves_t1", None),
    ("work_gloves_t2", Some("plate_bronze")),
    ("work_gloves_t3", Some("plate_steel")),
];
/// 熬釜收的基料，与 `mw-mod-magic` 的站点一致。
const POTIONS: [&str; 8] = [
    "swift", "light", "hardy", "keen", "deft", "breath", "heat", "forage",
];

pub(super) fn add(b: &mut Book<'_>) {
    for r in INFUSION_RECIPES {
        let mut needs = vec![r.main];
        for &(item, n) in r.sides {
            needs.extend(std::iter::repeat_n(item, n));
        }
        needs.push(TABLE);
        b.add(r.id, Way::Interact, &needs, "infusion");
    }
    for name in POTIONS {
        let potion = format!("potion_{name}");
        let base = format!("brew_base_{name}");
        b.add(&potion, Way::Interact, &[&base, CAULDRON], "cauldron");
    }
    for &(garment, plate) in GARMENTS {
        let mut needs = vec!["cloth", SEWING];
        needs.extend(plate);
        b.add(garment, Way::Interact, &needs, "sewing");
    }
}
