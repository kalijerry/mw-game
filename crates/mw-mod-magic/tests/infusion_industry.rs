//! 工业互通注谐：每条配方按配方顺序放料即稳定，喂够谐质后出写明的件数。

use mw_mod_magic::{InfusionTable, INFUSION_RECIPES};
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::Site;

/// （产物，件数，要吃的工业产物）。
const ROUTES: [(&str, u64, &str); 6] = [
    ("ingot_steel", 3, "coke"),
    ("boule_silicon", 1, "coke"),
    ("plate_plastic", 3, "catalyst"),
    ("cement", 6, "slag"),
    ("ingot_stainless", 4, "ingot_steel"),
    ("catalyst", 2, "plate_aluminum"),
];

#[test]
fn every_route_eats_an_industrial_item_and_yields_its_batch() {
    for (id, count, industrial) in ROUTES {
        let r = INFUSION_RECIPES.iter().find(|r| r.id == id).unwrap();
        let mut items = vec![r.main];
        for &(item, n) in r.sides {
            items.extend(std::iter::repeat_n(item, n));
        }
        assert!(items.contains(&industrial), "{id}");

        let mut t = InfusionTable::place(&["1"]).unwrap();
        for item in &items {
            t.edit("store", &[item, "1"]).unwrap();
        }
        t.edit("infuse", &[id]).unwrap();
        let mut now = 0;
        while let Some((essence, n)) = t.view().need() {
            t.edit("fill", &[&essence, &n.to_string()]).unwrap();
            t.advance(now, now + 60_000, 0);
            now += 60_000;
            assert!(now < 3_600_000, "{id} 一直喂不满");
        }
        assert_eq!(t.view().stock(), vec![(id.to_owned(), count)], "{id}");
    }
}
