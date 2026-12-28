//! 魔法站点做出来、配方表里没有的东西：注谐台（主材、副材加一级台）、熬釜（基料加釜）和缝纫台（布和补强板）。

use super::Book;
use mw_items::source::Way;
use mw_mod_magic::INFUSION_RECIPES;

/// 配方 `id` 要的主材与副材；台上的物品（主材在前）已经对得上时为 `None`。
pub fn infusion_needs(
    id: &str,
    on_table: &[String],
) -> Option<(&'static str, &'static [(&'static str, usize)])> {
    let r = INFUSION_RECIPES.iter().find(|r| r.id == id)?;
    let mut have: Vec<&str> = on_table.iter().skip(1).map(String::as_str).collect();
    let mut want: Vec<&str> = r
        .sides
        .iter()
        .flat_map(|&(item, n)| std::iter::repeat_n(item, n))
        .collect();
    have.sort_unstable();
    want.sort_unstable();
    let fits = on_table.first().is_some_and(|c| c == r.main) && have == want;
    (!fits).then_some((r.main, r.sides))
}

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

const DRINKABLE: [&str; 6] = ["light", "swift", "hardy", "breath", "heat", "forage"];
/// 瓶型后缀、要加的修饰、能出这种瓶的基料。
const BOTTLES: [(&str, &str, &[&str]); 3] = [
    ("long", "brew_mod_extend", &DRINKABLE),
    ("splash", "brew_mod_spread", &DRINKABLE),
    (
        "strong",
        "brew_mod_amplify",
        &["light", "swift", "hardy", "forage"],
    ),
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
    for (form, modifier, names) in BOTTLES {
        for name in names.iter() {
            let potion = format!("potion_{name}_{form}");
            let base = format!("brew_base_{name}");
            let needs = [base.as_str(), modifier, CAULDRON];
            b.add(&potion, Way::Interact, &needs, "cauldron");
        }
    }
    // 修饰投错的锅出浊液。
    let spoiled = [
        "brew_base_light",
        "brew_mod_extend",
        "brew_mod_spread",
        CAULDRON,
    ];
    b.add("brew_dregs", Way::Interact, &spoiled, "cauldron");
    for &(garment, plate) in GARMENTS {
        let mut needs = vec!["cloth", SEWING];
        needs.extend(plate);
        b.add(garment, Way::Interact, &needs, "sewing");
    }
}
