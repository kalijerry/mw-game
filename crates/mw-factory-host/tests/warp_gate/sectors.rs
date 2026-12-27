//! 扇区件配方：都要七档部件和星熔件，三种段型要的东西不一样。

use super::high_sectors;
use mw_mod_endgame_site::{Sector, SectorKind};

#[test]
fn every_warp_sector_needs_tier_seven_and_stellar_parts() {
    let (items, recipes) = mw_content::endgame_items().unwrap();
    for sector in Sector::all() {
        let key = sector.item_key();
        let id = items.id(key).unwrap();
        for recipe in recipes.all().iter().filter(|r| r.output.item == id) {
            let used: Vec<&str> = recipe
                .ingredients()
                .iter()
                .map(|s| items.get(s.item).key.as_str())
                .collect();
            // 返工料本身就是一件扇区件，只换一件星熔件。
            let rework = used.iter().any(|k| k.ends_with("_rework"));
            assert!(
                rework || used.iter().any(|k| k.ends_with("_t7")),
                "{key}: {used:?}"
            );
            let stellar = used.iter().any(|k| k.starts_with("stellar_"));
            assert!(stellar, "{key}: {used:?}");
        }
    }
    // 三种段型要的东西不一样。
    let needs = |kind| {
        let sector = high_sectors().find(|s| s.kind == kind).unwrap();
        let id = items.id(sector.item_key()).unwrap();
        let recipe = recipes.all().iter().find(|r| r.output.item == id).unwrap();
        let used = recipe.ingredients().into_iter().map(|s| s.item);
        used.collect::<Vec<_>>()
    };
    let [a, b, c] = SectorKind::ALL.map(needs);
    assert!(a != b && b != c && a != c);
}
