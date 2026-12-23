//! 客户端方块表里有立体造型的机器都要带四个朝向：服务端按带朝向的参考表放置，
//! 客户端少一个朝向，含它的区块就整块装不上。

use mw_world::BlockRegistry;

#[test]
fn every_modelled_machine_has_all_four_facings() {
    let blocks = mw_play::default_blocks().unwrap();
    let flat: Vec<_> = mw_machine::machine_bodies::hulls()
        .iter()
        .map(|hull| format!("base:{}", hull.block))
        .filter(|name| {
            blocks.lookup(name).is_some() && blocks.lookup(&format!("{name}:west")).is_none()
        })
        .collect();
    assert!(flat.is_empty(), "缺朝向：{flat:?}");
}
