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

/// 朝哪边摆都要能右键开窗、放料。
#[test]
fn a_window_machine_is_usable_whichever_way_it_faces() {
    let blocks = mw_play::default_blocks().unwrap();
    let mut dead = Vec::new();
    for name in mw_content::shell_window_blocks().unwrap() {
        if !blocks.lookup(&name).is_some_and(|id| blocks.is_usable(id)) {
            continue;
        }
        for facing in ["east", "south", "west"] {
            let turned = format!("{name}:{facing}");
            if blocks
                .lookup(&turned)
                .is_some_and(|id| !blocks.is_usable(id))
            {
                dead.push(turned);
            }
        }
    }
    assert!(dead.is_empty(), "右键没反应：{dead:?}");
}
