//! 每条流体配方的功率，能做它的最低档机器都得收得下：收不下的机器永远开不了工。

use mw_content::default_items;
use mw_content::Content;
use mw_world::{BlockId, BlockRegistry, Registry};

#[test]
fn every_offered_recipe_fits_the_machine_port() {
    let (items, recipes) = default_items().unwrap();
    let mut reg = Registry::new();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let chem = Content::load_shell_chem(&items, &recipes, &reg).unwrap();
    let mut bad = Vec::new();
    for id in (1..reg.len() as u32).map(BlockId) {
        let name = &reg.def(id).unwrap().name;
        let Some(tier) = name
            .rsplit_once("_t")
            .and_then(|(_, t)| t.parse::<u32>().ok())
        else {
            continue;
        };
        let port = 10 * 3_u64.pow(tier) * 1000;
        for r in chem.recipes_for(id) {
            let power = r.modes[0].power;
            if power > port {
                bad.push(format!("{name}: {}", power / 1000));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
