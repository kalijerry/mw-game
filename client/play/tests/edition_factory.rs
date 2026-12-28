//! 每个版本的配方数据都装得起工厂线：有一条装不进，服务端整条工厂线都不开。
#![cfg(feature = "factory")]

use mw_content::Content;
use mw_packs::Edition;

#[test]
fn every_edition_assembles_the_factory_line() {
    let blocks = mw_play::default_blocks().unwrap();
    for edition in Edition::ALL {
        let (items, recipes) = mw_play::edition_items(edition).unwrap();
        let loaded = [
            Content::load(&items, &recipes, &blocks),
            Content::load_chem(&items, &recipes, &blocks),
            Content::load_shell(&items, &recipes, &blocks),
            Content::load_shell_chem(&items, &recipes, &blocks),
            Content::load_power_shard(&items, &recipes, &blocks),
        ];
        for content in loaded {
            if let Err(e) = content {
                panic!("{}：{}", edition.id(), e.0);
            }
        }
    }
}
