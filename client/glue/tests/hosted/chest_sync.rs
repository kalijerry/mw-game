//! 联机箱子：服务端容器内容整个换掉本机副本；装不进时本机副本不动。
use super::{world, World};
use mw_items::ItemStack;
use mw_mod_containers::{Chest, Containers};
use mw_net_glue::Window;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;

#[test]
fn server_contents_replace_the_local_chest_and_bad_input_leaves_it_alone() {
    let mut w = world(2026);
    let World { bench: b, .. } = &mut w;
    b.set([-2, 0, 0], "base:chest").unwrap();
    b.beats(3).unwrap();
    let at = b.at(-2, 0, 0);
    b.hold("cobble", 8).unwrap();
    let quick = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: b.inv.selected as u16,
        slot2: 0,
        button: 0,
        count: 8,
    };
    b.slots(Window::Container([at.x, at.y, at.z]), &[quick])
        .unwrap();
    b.until("圆石进箱", |b| b.count("cobble") == 0).unwrap();
    let bytes = b.chest(at).unwrap().expect("那里是个箱子");

    let cobble = ItemStack::new(b.items.id("cobble").unwrap(), 8);
    let dirt = ItemStack::new(b.items.id("dirt").unwrap(), 2);
    b.game.install_remote_chest(at, &bytes).unwrap();
    let local = b.game.chest_at(at).unwrap();
    local.write().unwrap().set_slot(5, Some(dirt));
    b.game.install_remote_chest(at, &bytes).unwrap();
    let got = local.read().unwrap().slots().to_vec();
    assert_eq!(got[0], Some(cobble));
    assert_eq!(got[5], None, "本机改过的内容被服务端内容整个换掉");

    // 该处没有容器、格数不符、编码损坏：都报错，本机箱子不动。
    let other = b.at(-2, 0, 1);
    assert!(b.game.install_remote_chest(other, &bytes).is_err());
    let mut wrong = Containers::new(b.items.clone());
    wrong.insert([at.x, at.y, at.z], Chest::new(9, b.items.clone()));
    let wrong = wrong.encode().unwrap();
    assert!(b.game.install_remote_chest(at, &wrong).is_err());
    let cut = &bytes[..bytes.len() - 1];
    assert!(b.game.install_remote_chest(at, cut).is_err());
    assert_eq!(local.read().unwrap().slots()[0], Some(cobble));
}
