//! 注谐台做出来的东西：主材、副材加一座注谐台。台子做得出来的档次都能做，这里记一级台。

use super::Book;
use mw_items::source::Way;
use mw_mod_magic::INFUSION_RECIPES;

const TABLE: &str = "infusion_table_t1";

pub(super) fn add(b: &mut Book<'_>) {
    for r in INFUSION_RECIPES {
        let mut needs = vec![r.main];
        for &(item, n) in r.sides {
            needs.extend(std::iter::repeat_n(item, n));
        }
        needs.push(TABLE);
        b.add(r.id, Way::Interact, &needs, "infusion");
    }
}
